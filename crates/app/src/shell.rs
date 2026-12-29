//! GPUI shell view and window setup for Manja.
//!
//! The shell owns the official-GPUI window, focus, the single
//! `editor::Editor`, viewport/scroll state, the highlight provider hook,
//! and keyboard-only workflow prompts (find, save-as, open). Keyboard input is
//! translated through the pure `keymap` table, then either executed on the
//! editor or routed through [`crate::commands`]. When a prompt is active, prompt
//! key handling takes priority and Escape cancels the prompt before modal editor
//! mode changes.
//!
//! GPUI 0.3 API shape (verified against the published `gpui` 0.3.0 crate):
//! - Entry point: `gpui_platform::application().run(|cx: &mut App| { ... })`.
//! - Window creation: `cx.open_window(WindowOptions { window_bounds,
//!   titlebar: Some(TitlebarOptions { title: Some("Manja".into()), .. }),
//!   ..Default::default() }, |window, cx| cx.new(|cx| Shell::new(window, cx, editor, plugin_dir)))`.
//! - Views implement `Render::render(&mut self, &mut Window, &mut Context<Self>)`.
//! - Key input is read with `Div::on_key_down`; Escape is never bound to quit.
//!   Smoke-trigger Escape dispatches the explicit `Quit` action instead.
//! - Clipboard uses `App::read_from_clipboard` / `App::write_to_clipboard` with
//!   `ClipboardItem::new_string`.
//! - IME/text composition uses `EntityInputHandler` registered each paint with
//!   `Window::handle_input(&focus_handle, ElementInputHandler::new(bounds, entity), cx)`.

use std::{ops::Range, path::PathBuf};

use editor::{Editor, TextRange, Version};
use gpui::{
    App, Bounds, ClipboardItem, Context, EntityInputHandler, FocusHandle, KeyBinding, KeyDownEvent,
    Keystroke, MouseButton, Point, Render, ScrollDelta, ScrollEvent, SharedString, TitlebarOptions,
    UTF16Selection, Window, WindowBounds, WindowOptions, actions, div, prelude::*, px, rgb, size,
};

use crate::{
    clipboard::{self, ClipboardBackend},
    commands::{ShellCommand, ShellEffect, ShellModel},
    consts::{
        COLOR_BORDER, COLOR_EDITOR_BG, COLOR_MUTED, COLOR_PANEL_BG, COLOR_PROMPT_BG,
        COLOR_STATUS_BG, COLOR_TEXT, DEFAULT_WINDOW_SIZE, HEADER_HEIGHT, LINE_HEIGHT,
        MINIMUM_WINDOW_SIZE, PROMPT_HEIGHT, STATUS_HEIGHT,
    },
    editorview::{self, EditorInput, EditorRenderData, RenderRow},
    error::{ClipboardError, ClipboardFailure},
    find::{self, FindResults, SelectionSnapshot},
    highlight::{HighlightProvider, SyntaxHighlighter, TokenSpan},
    keymap::{self, AppCommand, KeyInput, KeyModifiers},
    prompt::{self, PromptBuffer, PromptKeyEvent, PromptKind},
    types::FindSession,
    view::{self, ViewportState},
};

use backend::GpuiClipboard;
mod backend;
pub use runner::Shell;
mod runner;

#[cfg(test)]
#[path = "../tests/shell.rs"]
mod tests;

actions!(
    manja,
    [
        Quit,
        CloseWindow,
        NewDocument,
        OpenDocument,
        SaveDocument,
        SaveDocumentAs,
        FindInDocument,
        ToggleCommandPalette,
        Boom
    ]
);

/// Bind shell keybindings. Ctrl/Cmd+Q quits and Ctrl/Cmd+W closes the window;
/// Escape is intentionally not bound so prompts/editor can handle it first.
/// Editor keys (typing, navigation, undo/redo, save, copy/cut/paste) go
/// through `keymap`; document workflows dispatch actions handled by `Shell`.
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-q", Quit, None),
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("ctrl-w", CloseWindow, None),
        KeyBinding::new("cmd-w", CloseWindow, None),
        KeyBinding::new("ctrl-n", NewDocument, None),
        KeyBinding::new("cmd-n", NewDocument, None),
        KeyBinding::new("ctrl-o", OpenDocument, None),
        KeyBinding::new("cmd-o", OpenDocument, None),
        KeyBinding::new("ctrl-s", SaveDocument, None),
        KeyBinding::new("cmd-s", SaveDocument, None),
        KeyBinding::new("ctrl-shift-s", SaveDocumentAs, None),
        KeyBinding::new("cmd-shift-s", SaveDocumentAs, None),
        KeyBinding::new("ctrl-f", FindInDocument, None),
        KeyBinding::new("cmd-f", FindInDocument, None),
        KeyBinding::new("ctrl-shift-p", ToggleCommandPalette, None),
        KeyBinding::new("cmd-shift-p", ToggleCommandPalette, None),
    ]);
}

/// Build the main window options: centered, 1200x800, titled "Manja".
pub fn window_options(cx: &App) -> WindowOptions {
    let bounds = Bounds::centered(
        None,
        size(px(DEFAULT_WINDOW_SIZE.0), px(DEFAULT_WINDOW_SIZE.1)),
        cx,
    );
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(MINIMUM_WINDOW_SIZE.0), px(MINIMUM_WINDOW_SIZE.1))),
        titlebar: Some(TitlebarOptions {
            title: Some(SharedString::from("Manja")),
            ..Default::default()
        }),
        app_id: Some(String::from("manja")),
        ..Default::default()
    }
}

struct PromptSession {
    kind: PromptKind,
    buffer: PromptBuffer,
    find: Option<FindSession>,
}

impl PromptSession {
    /// Creates an active prompt session from its kind, buffer, and optional
    /// find state.
    pub(super) fn new(kind: PromptKind, buffer: PromptBuffer, find: Option<FindSession>) -> Self {
        Self { kind, buffer, find }
    }

    /// Releases the prompt buffer and any find state owned by the session.
    pub(super) fn destroy(self) {
        let Self {
            kind: _,
            buffer,
            find,
        } = self;
        buffer.destroy();
        if let Some(find) = find {
            find.destroy();
        }
    }
}

fn clipboard_failure_status(action: &str, failure: ClipboardFailure) -> String {
    match failure {
        ClipboardFailure::NoSelection => format!("{action} skipped: no selection"),
        ClipboardFailure::Unavailable => format!("{action} skipped: clipboard unavailable"),
        ClipboardFailure::NoText => format!("{action} skipped: clipboard has no text"),
        ClipboardFailure::Failed(message) => format!("{action} failed: {message}"),
    }
}

fn clipboard_error_status(action: &str, error: ClipboardError) -> String {
    match error {
        ClipboardError::Unavailable => format!("{action} skipped: clipboard unavailable"),
        ClipboardError::Failed(message) => format!("{action} failed: {message}"),
    }
}

/// Opens `raw_path` into `editor`, replacing the document only on success.
fn try_open_document(editor: &mut Editor, raw_path: &str) -> Result<String, String> {
    let Some(path) = prompt::parse_path(raw_path) else {
        return Err(String::from("Open skipped: empty path"));
    };
    match Editor::open_file(&path) {
        Ok(opened) => {
            let status = format!("Opened {}", path.display());
            *editor = opened;
            Ok(status)
        }
        Err(error) => Err(format!("Open failed: {error}")),
    }
}

/// Saves `editor` to `raw_path`, keeping the document unchanged on failure.
fn try_save_document(editor: &mut Editor, raw_path: &str) -> Result<String, String> {
    let Some(path) = prompt::parse_path(raw_path) else {
        return Err(String::from("Save-as skipped: empty path"));
    };
    match editor.save_to(&path) {
        Ok(()) => Ok(format!("Saved {}", path.display())),
        Err(error) => Err(format!("Save failed: {error}")),
    }
}

fn visible_rows(window: &Window, extra_chrome_px: f32) -> usize {
    view::visible_row_count(
        window.viewport_size().height.as_f32(),
        HEADER_HEIGHT + STATUS_HEIGHT + extra_chrome_px,
        LINE_HEIGHT,
    )
}

fn key_input_from_keystroke(keystroke: &Keystroke) -> KeyInput {
    KeyInput::new(
        keystroke.key.clone(),
        keystroke.key_char.clone(),
        KeyModifiers {
            control: keystroke.modifiers.control,
            platform: keystroke.modifiers.platform,
            alt: keystroke.modifiers.alt,
            shift: keystroke.modifiers.shift,
            function: keystroke.modifiers.function,
        },
    )
}

fn utf16_offset_for_byte(text: &str, byte_offset: usize) -> usize {
    let mut byte = byte_offset.min(text.len());
    while byte > 0 && !text.is_char_boundary(byte) {
        byte -= 1;
    }
    text[..byte].encode_utf16().count()
}

fn byte_from_utf16(text: &str, utf16_offset: usize) -> usize {
    let mut utf16 = 0usize;
    for (byte, ch) in text.char_indices() {
        if utf16 >= utf16_offset {
            return byte;
        }
        utf16 += ch.len_utf16();
    }
    text.len()
}

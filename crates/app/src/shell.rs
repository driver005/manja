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
//!   ..Default::default() }, |window, cx| cx.new(|cx| Shell::new(window, cx, editor)))`.
//! - Views implement `Render::render(&mut self, &mut Window, &mut Context<Self>)`.
//! - Key input is read with `Div::on_key_down`; Escape is never bound to quit.
//!   Smoke-trigger Escape dispatches the explicit `Quit` action instead.
//! - Clipboard uses `App::read_from_clipboard` / `App::write_to_clipboard` with
//!   `ClipboardItem::new_string`.
//! - IME/text composition uses `EntityInputHandler` registered each paint with
//!   `Window::handle_input(&focus_handle, ElementInputHandler::new(bounds, entity), cx)`.

use std::ops::Range;

use editor::{Editor, TextRange, Version};
use gpui::{
    App, Bounds, ClipboardItem, Context, EntityInputHandler, FocusHandle, KeyBinding, KeyDownEvent,
    Keystroke, MouseButton, Point, Render, ScrollDelta, ScrollEvent, SharedString, TitlebarOptions,
    UTF16Selection, Window, WindowBounds, WindowOptions, actions, div, prelude::*, px, rgb, size,
};

use crate::{
    clipboard::{self, ClipboardBackend, ClipboardError, ClipboardFailure},
    commands::{ShellCommand, ShellEffect, ShellModel},
    editor_view::{self, EditorInput, EditorRenderData, LINE_HEIGHT, RenderRow},
    find::{self, FindResults, SelectionSnapshot},
    highlight::{HighlightProvider, SyntaxHighlighter, TokenSpan},
    keymap::{self, AppCommand, KeyInput, KeyModifiers},
    prompt::{self, PromptBuffer, PromptKeyEvent, PromptKind},
    view::{self, ViewportState},
};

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

/// Default window dimensions in logical pixels.
pub const DEFAULT_WINDOW_SIZE: (f32, f32) = (1200.0, 800.0);
/// Minimum window dimensions in logical pixels.
pub const MINIMUM_WINDOW_SIZE: (f32, f32) = (640.0, 480.0);
/// Header height in logical pixels.
pub const HEADER_HEIGHT: f32 = 36.0;
/// Status bar height in logical pixels.
pub const STATUS_HEIGHT: f32 = 24.0;
/// Prompt bar height in logical pixels.
pub const PROMPT_HEIGHT: f32 = 28.0;

const COLOR_EDITOR_BG: u32 = 0x1e1e1e;
const COLOR_PANEL_BG: u32 = 0x252526;
const COLOR_PROMPT_BG: u32 = 0x2d2d30;
const COLOR_STATUS_BG: u32 = 0x007acc;
const COLOR_BORDER: u32 = 0x333333;
const COLOR_TEXT: u32 = 0xd4d4d4;
const COLOR_MUTED: u32 = 0x858585;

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

#[cfg(test)]
mod tests {
    use super::*;
    use editor::Mode;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_path(name: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos();
        std::env::temp_dir().join(format!(
            "manja-shell-test-{name}-{}-{nanos}.txt",
            std::process::id()
        ))
    }

    #[test]
    fn pasted_text_normalizes_to_editor_line_ending() {
        assert_eq!(
            clipboard::normalize_pasted_text("a\r\nb\rc", editor::LineEnding::Lf),
            "a\nb\nc"
        );
        assert_eq!(
            clipboard::normalize_pasted_text("a\r\nb\nc", editor::LineEnding::CrLf),
            "a\r\nb\r\nc"
        );
    }

    #[test]
    fn mode_and_editor_commands_route_through_keymap() {
        let mut editor = Editor::new("one");
        assert_eq!(editor.mode(), Mode::Normal);
        let input = KeyInput::new("i", None::<String>, KeyModifiers::default());
        let command = keymap::map_key(editor.mode(), &input).unwrap();
        assert!(keymap::execute_on_editor(&mut editor, &command));
        assert_eq!(editor.mode(), Mode::Insert);
        let esc = KeyInput::new("escape", None::<String>, KeyModifiers::default());
        let command = keymap::map_key(editor.mode(), &esc).unwrap();
        assert!(keymap::execute_on_editor(&mut editor, &command));
        assert_eq!(editor.mode(), Mode::Normal);
    }

    #[test]
    fn prompt_escape_closes_prompt_before_mode_change() {
        let mut editor = Editor::new("abc");
        editor.set_mode(Mode::Insert);
        let input = KeyInput::new("escape", None::<String>, KeyModifiers::default());
        // While a prompt is active the shell routes Escape to the prompt
        // handler; the editor mode remains Insert.
        assert_eq!(prompt::map_prompt_key(&input), PromptKeyEvent::Cancel);
        assert_eq!(editor.mode(), Mode::Insert);
        // Without a prompt, the editor keymap handles Escape as a mode change.
        let command = keymap::map_key(editor.mode(), &input).unwrap();
        assert!(keymap::execute_on_editor(&mut editor, &command));
        assert_eq!(editor.mode(), Mode::Normal);
    }

    #[test]
    fn open_missing_path_reports_error_and_keeps_document() {
        let mut editor = Editor::new("keep this document");
        let missing = temp_path("missing-open");
        let error = try_open_document(&mut editor, &missing.display().to_string())
            .expect_err("missing file must fail");
        assert!(error.starts_with("Open failed:"), "{error}");
        assert_eq!(editor.text(), "keep this document");
        assert_eq!(editor.path(), None);
    }

    #[test]
    fn open_empty_path_is_rejected_without_touching_document() {
        let mut editor = Editor::new("unchanged");
        let error = try_open_document(&mut editor, "   ").expect_err("empty path must fail");
        assert_eq!(error, "Open skipped: empty path");
        assert_eq!(editor.text(), "unchanged");
    }

    #[test]
    fn open_valid_path_replaces_document_and_resets_mode() {
        let path = temp_path("open-valid");
        std::fs::write(&path, "line one\nline two\n").expect("write fixture");
        let mut editor = Editor::new("old");
        editor.set_mode(Mode::Insert);
        let status = try_open_document(&mut editor, &format!("  {}  ", path.display()))
            .expect("open fixture");
        let _ = std::fs::remove_file(&path);
        assert!(status.starts_with("Opened "));
        assert_eq!(editor.text(), "line one\nline two\n");
        assert_eq!(editor.path(), Some(path.as_path()));
        assert_eq!(editor.mode(), Mode::Normal);
    }

    #[test]
    fn save_as_writes_and_errors_keep_document() {
        let path = temp_path("save-as");
        let mut editor = Editor::new("saved text");
        let status =
            try_save_document(&mut editor, &format!(" {} ", path.display())).expect("save-as");
        assert_eq!(status, format!("Saved {}", path.display()));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "saved text");
        assert_eq!(editor.path(), Some(path.as_path()));
        assert!(!editor.is_dirty());
        let _ = std::fs::remove_file(&path);

        let mut editor = Editor::new("keep me");
        let missing_dir = temp_path("no-such-dir").join("file.txt");
        let error = try_save_document(&mut editor, &missing_dir.display().to_string())
            .expect_err("missing directory must fail");
        assert!(error.starts_with("Save failed:"), "{error}");
        assert_eq!(editor.text(), "keep me");
        assert_eq!(editor.path(), None);
    }
}

use find_session::FindSession;
mod find_session;
use gpui_clipboard::GpuiClipboard;
mod gpui_clipboard;
pub use shell_core::Shell;
mod shell_core;

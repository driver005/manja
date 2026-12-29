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

struct FindSession {
    case_sensitive: bool,
    results: FindResults,
    prior_selection: SelectionSnapshot,
    applied_selection: bool,
}

struct GpuiClipboard<'a, 'b> {
    cx: &'a mut Context<'b, Shell>,
}

impl ClipboardBackend for GpuiClipboard<'_, '_> {
    fn read_text(&mut self) -> Result<Option<String>, ClipboardError> {
        let Some(item) = self.cx.read_from_clipboard() else {
            return Err(ClipboardError::Unavailable);
        };
        Ok(item.text())
    }

    fn write_text(&mut self, text: &str) -> Result<(), ClipboardError> {
        self.cx
            .write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
        Ok(())
    }
}

/// Root application view.
pub struct Shell {
    model: ShellModel,
    editor: Editor,
    viewport: ViewportState,
    highlight: Box<dyn HighlightProvider>,
    focus_handle: FocusHandle,
    last_window_title: String,
    prompt: Option<PromptSession>,
    ime_preview: Option<String>,
}

impl Shell {
    /// Create the shell view, load its document state, and move focus to it.
    pub fn new(window: &mut Window, cx: &mut Context<Self>, editor: Editor) -> Self {
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        let rows = visible_rows(window, 0.0);
        let title = view::document_title(editor.path(), editor.is_dirty());
        window.set_window_title(&title);
        let highlight = SyntaxHighlighter::new();
        let mut model = ShellModel::new();
        if !highlight.has_syntax_service() {
            let detail = highlight.error().unwrap_or("syntax service unavailable");
            model.set_status(format!("Syntax highlighting unavailable: {detail}"));
        }
        Self {
            model,
            editor,
            viewport: ViewportState::new(rows),
            highlight: Box::new(highlight),
            focus_handle,
            last_window_title: title,
            prompt: None,
            ime_preview: None,
        }
    }

    /// Run one shell command through the pure model and apply its effect.
    ///
    /// This is the single dispatch point for keyboard actions and the smoke
    /// test. Editor keyboard input shares the same editor operations but is
    /// translated through [`crate::keymap`].
    pub fn dispatch(&mut self, command: ShellCommand, window: &mut Window, cx: &mut Context<Self>) {
        // Action-driven shell commands own their chord; stop it before the
        // general key-down editor handler sees the same press.
        cx.stop_propagation();
        if self.prompt.is_some()
            && !matches!(
                command,
                ShellCommand::Quit | ShellCommand::CloseWindow | ShellCommand::Boom
            )
        {
            self.model
                .set_status("Finish the active prompt first (Enter confirm, Esc cancel)");
            cx.notify();
            return;
        }
        let effect = self.model.apply(command);
        match command {
            ShellCommand::NewDocument => {
                self.editor = Editor::new("");
                self.viewport = ViewportState::new(visible_rows(window, 0.0));
                self.highlight.reset();
                self.prompt = None;
                self.ime_preview = None;
                self.model.set_status("New untitled document");
            }
            ShellCommand::OpenDocument => self.open_open_prompt(),
            ShellCommand::SaveDocumentAs => self.open_save_as_prompt(),
            ShellCommand::FindInDocument => self.open_find_prompt(),
            ShellCommand::SaveDocument => self.save_document(),
            ShellCommand::Quit
            | ShellCommand::CloseWindow
            | ShellCommand::ToggleCommandPalette
            | ShellCommand::Boom => {}
        }
        cx.notify();
        match effect {
            ShellEffect::None => {}
            ShellEffect::CloseWindow => window.remove_window(),
            ShellEffect::Quit => {
                window.remove_window();
                cx.quit();
            }
        }
    }

    fn line_count(&self) -> usize {
        self.editor.line_count().max(1)
    }

    fn sync_cursor_visible(&mut self) {
        let cursor_line = self.editor.cursor_position().line;
        let line_count = self.line_count();
        self.viewport.ensure_line_visible(cursor_line, line_count);
        self.viewport.clamp(line_count);
    }

    fn scroll_to_offset(&mut self, offset: usize) {
        let line = self.editor.offset_to_position(offset).line;
        let line_count = self.line_count();
        self.viewport.ensure_line_visible(line, line_count);
        self.viewport.clamp(line_count);
    }

    fn open_find_prompt(&mut self) {
        if self.prompt.is_some() {
            return;
        }
        self.ime_preview = None;
        let prior_selection = SelectionSnapshot::capture(&self.editor);
        self.prompt = Some(PromptSession {
            kind: PromptKind::Find,
            buffer: PromptBuffer::new(),
            find: Some(FindSession {
                case_sensitive: true,
                results: FindResults::empty(),
                prior_selection,
                applied_selection: false,
            }),
        });
        self.model
            .set_status("Find: type query (Enter next, Shift+Enter previous, Esc cancel)");
    }

    fn open_save_as_prompt(&mut self) {
        if self.prompt.is_some() {
            return;
        }
        self.ime_preview = None;
        let initial = self
            .editor
            .path()
            .map(|path| path.display().to_string())
            .unwrap_or_default();
        self.prompt = Some(PromptSession {
            kind: PromptKind::SaveAs,
            buffer: PromptBuffer::from_text(initial),
            find: None,
        });
        self.model
            .set_status("Save as: type path (Enter save, Esc cancel)");
    }

    fn open_open_prompt(&mut self) {
        if self.prompt.is_some() {
            return;
        }
        self.ime_preview = None;
        self.prompt = Some(PromptSession {
            kind: PromptKind::Open,
            buffer: PromptBuffer::new(),
            find: None,
        });
        self.model
            .set_status("Open: type path (Enter open, Esc cancel)");
    }

    fn refresh_find_after_edit(&mut self) {
        let Some(prompt) = self.prompt.as_ref() else {
            return;
        };
        if prompt.kind != PromptKind::Find {
            return;
        }
        let Some(find) = prompt.find.as_ref() else {
            return;
        };
        let query = prompt.buffer.text().to_owned();
        let case_sensitive = find.case_sensitive;
        let prior = find.prior_selection.clone();
        let was_applied = find.applied_selection;

        if query.is_empty() {
            if let Some(find) = self.prompt.as_mut().and_then(|p| p.find.as_mut()) {
                find.results = FindResults::empty();
                find.applied_selection = false;
            }
            if was_applied {
                prior.restore(&mut self.editor);
                self.sync_cursor_visible();
            }
            self.model.set_status("Find: empty query (search cleared)");
            return;
        }

        let text = self.editor.text();
        let results = FindResults::new(&text, &query, case_sensitive);
        let current = results.current_range();
        let total = results.len();
        let ordinal = results.current_ordinal().unwrap_or(0);
        if let Some(find) = self.prompt.as_mut().and_then(|p| p.find.as_mut()) {
            find.results = results;
        }
        if let Some(range) = current {
            find::select_match(&mut self.editor, range);
            if let Some(find) = self.prompt.as_mut().and_then(|p| p.find.as_mut()) {
                find.applied_selection = true;
            }
            self.scroll_to_offset(range.start);
            self.model.set_status(format!("Find: {ordinal}/{total}"));
        } else {
            if was_applied {
                prior.restore(&mut self.editor);
                self.sync_cursor_visible();
            }
            if let Some(find) = self.prompt.as_mut().and_then(|p| p.find.as_mut()) {
                find.applied_selection = false;
            }
            self.model
                .set_status(format!("Find: no matches for \"{query}\""));
        }
    }

    fn after_prompt_buffer_edit(&mut self) {
        if let Some(prompt) = self.prompt.as_ref()
            && prompt.kind == PromptKind::Find
        {
            self.refresh_find_after_edit();
        }
    }

    fn find_step(&mut self, reverse: bool) {
        let Some((empty, total)) = self.prompt.as_ref().and_then(|p| {
            p.find
                .as_ref()
                .map(|f| (p.buffer.is_empty(), f.results.len()))
        }) else {
            return;
        };
        if empty {
            self.model.set_status("Find: empty query (search cleared)");
            return;
        }
        if total == 0 {
            self.model.set_status("Find: no matches");
            return;
        }
        let Some((range, ordinal, total)) = self.prompt.as_mut().and_then(|p| {
            let find = p.find.as_mut()?;
            let range = if reverse {
                find.results.previous()
            } else {
                find.results.next()
            }?;
            find.applied_selection = true;
            Some((
                range,
                find.results.current_ordinal().unwrap_or(0),
                find.results.len(),
            ))
        }) else {
            return;
        };
        find::select_match(&mut self.editor, range);
        self.scroll_to_offset(range.start);
        self.model.set_status(format!("Find: {ordinal}/{total}"));
    }

    fn cancel_prompt(&mut self) {
        let Some(prompt) = self.prompt.take() else {
            return;
        };
        self.ime_preview = None;
        let title = prompt.kind.title();
        match (prompt.kind, prompt.find) {
            (PromptKind::Find, Some(find)) => {
                if find.applied_selection {
                    find.prior_selection.restore(&mut self.editor);
                    self.sync_cursor_visible();
                }
                self.model.set_status("Find cancelled");
            }
            _ => self.model.set_status(format!("{title} cancelled")),
        }
    }

    fn submit_prompt(&mut self, reverse: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(kind) = self.prompt.as_ref().map(|prompt| prompt.kind) else {
            return;
        };
        match kind {
            PromptKind::Find => self.find_step(reverse),
            PromptKind::SaveAs => {
                let raw = self
                    .prompt
                    .as_ref()
                    .map(|prompt| prompt.buffer.text().to_owned())
                    .unwrap_or_default();
                match try_save_document(&mut self.editor, &raw) {
                    Ok(status) => {
                        self.prompt = None;
                        self.ime_preview = None;
                        self.focus_handle.focus(window, cx);
                        self.model.set_status(status);
                    }
                    Err(error) => self.model.set_status(error),
                }
            }
            PromptKind::Open => {
                let raw = self
                    .prompt
                    .as_ref()
                    .map(|prompt| prompt.buffer.text().to_owned())
                    .unwrap_or_default();
                match try_open_document(&mut self.editor, &raw) {
                    Ok(status) => {
                        self.prompt = None;
                        self.ime_preview = None;
                        self.viewport = ViewportState::new(visible_rows(window, 0.0));
                        self.highlight.reset();
                        self.focus_handle.focus(window, cx);
                        self.model.set_status(status);
                    }
                    Err(error) => self.model.set_status(error),
                }
            }
        }
    }

    fn save_document(&mut self) {
        match self.editor.save() {
            Ok(()) => {
                let label = view::path_label(self.editor.path());
                self.model.set_status(format!("Saved {label}"));
            }
            Err(editor::EditorError::NoPath) => {
                self.model.set_status(
                    "Save skipped: untitled document has no path; use Ctrl/Cmd+Shift+S or pass a path on startup",
                );
            }
            Err(error) => {
                self.model.set_status(format!("Save failed: {error}"));
            }
        }
    }

    fn copy_selection(&mut self, cx: &mut Context<Self>) {
        let result = {
            let mut clipboard = GpuiClipboard { cx };
            clipboard::copy(&self.editor, &mut clipboard)
        };
        let status = match result {
            Ok(report) if report.normal_line => {
                format!("Copied current line ({} chars)", report.chars)
            }
            Ok(report) => format!("Copied selection ({} chars)", report.chars),
            Err(failure) => clipboard_failure_status("Copy", failure),
        };
        self.model.set_status(status);
    }

    fn cut_selection(&mut self, cx: &mut Context<Self>) {
        let result = {
            let mut clipboard = GpuiClipboard { cx };
            clipboard::cut(&mut self.editor, &mut clipboard)
        };
        let status = match result {
            Ok(chars) => {
                self.sync_cursor_visible();
                format!("Cut selection ({chars} chars)")
            }
            Err(failure) => clipboard_failure_status("Cut", failure),
        };
        self.model.set_status(status);
    }

    fn paste_from_clipboard(&mut self, cx: &mut Context<Self>) {
        let result = {
            let mut clipboard = GpuiClipboard { cx };
            clipboard::paste(&mut self.editor, &mut clipboard)
        };
        let status = match result {
            Ok(_) => String::from("Pasted clipboard text"),
            Err(failure) => clipboard_failure_status("Paste", failure),
        };
        self.model.set_status(status);
    }

    fn paste_into_prompt(&mut self, cx: &mut Context<Self>) {
        let read = {
            let mut clipboard = GpuiClipboard { cx };
            clipboard.read_text()
        };
        match read {
            Ok(Some(text)) if !text.is_empty() => {
                let changed = self
                    .prompt
                    .as_mut()
                    .is_some_and(|prompt| prompt.buffer.insert(&text));
                if changed {
                    self.after_prompt_buffer_edit();
                }
            }
            Ok(_) => self
                .model
                .set_status("Paste skipped: clipboard has no text"),
            Err(error) => self
                .model
                .set_status(clipboard_error_status("Paste", error)),
        }
    }

    fn apply_key_command(&mut self, command: AppCommand, cx: &mut Context<Self>) -> bool {
        match command {
            command @ (AppCommand::Editor(_) | AppCommand::AppendAfterCursor) => {
                keymap::execute_on_editor(&mut self.editor, &command);
                self.sync_cursor_visible();
                true
            }
            AppCommand::Paste => {
                self.paste_from_clipboard(cx);
                self.sync_cursor_visible();
                true
            }
            AppCommand::Copy => {
                self.copy_selection(cx);
                true
            }
            AppCommand::Cut => {
                self.cut_selection(cx);
                true
            }
            AppCommand::Save => {
                self.save_document();
                true
            }
            AppCommand::ScrollPage(direction) => {
                let line_count = self.line_count();
                self.viewport.scroll_page(direction, line_count);
                true
            }
        }
    }

    fn handle_prompt_key(&mut self, input: &KeyInput, window: &mut Window, cx: &mut Context<Self>) {
        let event = prompt::map_prompt_key(input);
        if !matches!(event, PromptKeyEvent::Ignore) {
            self.ime_preview = None;
        }
        match event {
            PromptKeyEvent::Cancel => {
                self.cancel_prompt();
                self.focus_handle.focus(window, cx);
            }
            PromptKeyEvent::PasteRequested => {
                self.paste_into_prompt(cx);
            }
            PromptKeyEvent::ToggleCase => {
                let mut changed = false;
                if let Some(find) = self.prompt.as_mut().and_then(|p| p.find.as_mut()) {
                    find.case_sensitive = !find.case_sensitive;
                    changed = true;
                }
                if changed {
                    self.after_prompt_buffer_edit();
                }
            }
            PromptKeyEvent::Submit { reverse } => {
                self.submit_prompt(reverse, window, cx);
            }
            other => {
                let changed = self
                    .prompt
                    .as_mut()
                    .is_some_and(|prompt| prompt::apply_buffer_key(&mut prompt.buffer, &other));
                if changed {
                    self.after_prompt_buffer_edit();
                }
            }
        }
    }

    fn handle_key_event(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = key_input_from_keystroke(&event.keystroke);
        if self.prompt.is_some() {
            self.handle_prompt_key(&input, window, cx);
            cx.stop_propagation();
            cx.notify();
            return;
        }
        let Some(command) = keymap::map_key(self.editor.mode(), &input) else {
            return;
        };
        self.ime_preview = None;
        if self.apply_key_command(command, cx) {
            cx.stop_propagation();
            cx.notify();
        }
    }

    fn handle_scroll_event(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        // GPUI reports wheel-down as negative y; positive lines scroll down.
        let lines_down = match event.delta {
            ScrollDelta::Lines(delta) => -delta.y,
            ScrollDelta::Pixels(delta) => -delta.y.as_f32() / LINE_HEIGHT,
        };
        let line_count = self.line_count();
        self.viewport.scroll_by_lines(lines_down, line_count);
        cx.notify();
    }

    fn render_data(&mut self, window: &Window) -> EditorRenderData {
        let line_count = self.line_count();
        let request = self.viewport.render_viewport(line_count);
        let version: Version = self.editor.version();
        let selection = self.editor.selection();
        let cursor = self.editor.cursor_position();
        let selection_ranges: Vec<TextRange> = selection.ranges;
        let search_ranges: Vec<TextRange> = self
            .prompt
            .as_ref()
            .and_then(|prompt| prompt.find.as_ref())
            .map(|find| find.results.matches().to_vec())
            .unwrap_or_default();
        let lines = self.editor.visible_lines(request);
        let visible_range = match (lines.first(), lines.last()) {
            (Some(first), Some(last)) => {
                first.range.start..last.range.start.saturating_add(last.text.len())
            }
            _ => 0..0,
        };
        self.highlight.prepare(&self.editor, visible_range);
        let rows = lines
            .into_iter()
            .map(|line| {
                let spans: Vec<TokenSpan> =
                    self.highlight
                        .spans(version, line.line, line.range.start, &line.text);
                RenderRow {
                    line: line.line,
                    content_start: line.range.start,
                    text: line.text.into_owned(),
                    spans,
                }
            })
            .collect();
        EditorRenderData {
            scroll_top: self.viewport.first_line(),
            cursor_line: cursor.line,
            cursor_byte_column: cursor.byte_column,
            selection_ranges,
            search_ranges,
            rows,
            focused: self.focus_handle.is_focused(window),
        }
    }

    fn render_header(&self) -> impl IntoElement {
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .h(px(HEADER_HEIGHT))
            .px_4()
            .bg(rgb(COLOR_PANEL_BG))
            .border_b_1()
            .border_color(rgb(COLOR_BORDER))
            .child(div().text_base().child("Manja"))
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(COLOR_MUTED))
                    .child(view::document_label(
                        self.editor.path(),
                        self.editor.is_dirty(),
                    )),
            )
    }

    fn render_editor_surface(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let data = self.render_data(window);
        let input = EditorInput {
            focus_handle: self.focus_handle.clone(),
            view: cx.entity(),
        };
        div()
            .id("editor-surface")
            .flex()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .on_scroll(cx.listener(|this, event: &ScrollEvent, _window, cx| {
                this.handle_scroll_event(event, cx);
            }))
            .child(editor_view::editor_view(data, Some(input)))
    }

    fn render_palette(&self) -> impl IntoElement {
        div()
            .flex_none()
            .px_3()
            .py_2()
            .border_t_1()
            .border_color(rgb(COLOR_BORDER))
            .bg(rgb(COLOR_PANEL_BG))
            .text_color(rgb(COLOR_TEXT))
            .child("Command palette placeholder")
    }

    fn prompt_bar_text(&self) -> String {
        let Some(prompt) = &self.prompt else {
            return String::new();
        };
        let display = prompt
            .buffer
            .display_with_caret(self.ime_preview.as_deref());
        let mut label = format!("{}: {display}", prompt.kind.title());
        if let Some(find) = &prompt.find {
            let current = find.results.current_ordinal().unwrap_or(0);
            let total = find.results.len();
            let case = if find.case_sensitive { "Aa" } else { "aa" };
            label.push_str(&format!("  [{current}/{total}]  [{case}]"));
        }
        label
    }

    fn render_prompt_bar(&self) -> impl IntoElement {
        div()
            .flex()
            .flex_none()
            .items_center()
            .h(px(PROMPT_HEIGHT))
            .px_3()
            .border_t_1()
            .border_color(rgb(COLOR_BORDER))
            .bg(rgb(COLOR_PROMPT_BG))
            .text_color(rgb(COLOR_TEXT))
            .child(self.prompt_bar_text())
    }

    fn status_left_text(&self) -> String {
        let base = format!(
            "{}  {}",
            view::path_label(self.editor.path()),
            self.model.status()
        );
        match (&self.prompt, &self.ime_preview) {
            (None, Some(preview)) if !preview.is_empty() => format!("{base}  IME: {preview}"),
            _ => base,
        }
    }

    fn render_status_bar(&self) -> impl IntoElement {
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .h(px(STATUS_HEIGHT))
            .px_3()
            .bg(rgb(COLOR_STATUS_BG))
            .text_sm()
            .child(self.status_left_text())
            .child(view::status_right(&self.editor))
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = view::document_title(self.editor.path(), self.editor.is_dirty());
        if self.last_window_title != title {
            window.set_window_title(&title);
            self.last_window_title = title;
        }
        let prompt_height = if self.prompt.is_some() {
            PROMPT_HEIGHT
        } else {
            0.0
        };
        let rows = visible_rows(window, prompt_height);
        let line_count = self.line_count();
        if rows != self.viewport.visible_rows() {
            // Window or prompt-bar resize: keep the cursor in view.
            let cursor_line = self.editor.cursor_position().line;
            self.viewport.resize(rows, line_count, cursor_line);
        } else {
            // Preserve wheel/page scroll position; cursor movement updates it
            // through `sync_cursor_visible` instead.
            self.viewport.clamp(line_count);
        }

        div()
            .key_context("ManjaShell")
            .track_focus(&self.focus_handle)
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(COLOR_EDITOR_BG))
            .text_color(rgb(COLOR_TEXT))
            .text_sm()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _event, window, cx| {
                    this.focus_handle.focus(window, cx);
                    cx.notify();
                }),
            )
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                this.handle_key_event(event, window, cx);
            }))
            .on_action(cx.listener(|this, _: &Quit, window, cx| {
                this.dispatch(ShellCommand::Quit, window, cx);
            }))
            .on_action(cx.listener(|this, _: &CloseWindow, window, cx| {
                this.dispatch(ShellCommand::CloseWindow, window, cx);
            }))
            .on_action(cx.listener(|this, _: &NewDocument, window, cx| {
                this.dispatch(ShellCommand::NewDocument, window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenDocument, window, cx| {
                this.dispatch(ShellCommand::OpenDocument, window, cx);
            }))
            .on_action(cx.listener(|this, _: &SaveDocument, window, cx| {
                this.dispatch(ShellCommand::SaveDocument, window, cx);
            }))
            .on_action(cx.listener(|this, _: &SaveDocumentAs, window, cx| {
                this.dispatch(ShellCommand::SaveDocumentAs, window, cx);
            }))
            .on_action(cx.listener(|this, _: &FindInDocument, window, cx| {
                this.dispatch(ShellCommand::FindInDocument, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleCommandPalette, window, cx| {
                this.dispatch(ShellCommand::ToggleCommandPalette, window, cx);
            }))
            .on_action(cx.listener(|this, _: &Boom, window, cx| {
                this.dispatch(ShellCommand::Boom, window, cx);
            }))
            .child(self.render_header())
            .child(self.render_editor_surface(window, cx))
            .when(self.model.palette_visible(), |element| {
                element.child(self.render_palette())
            })
            .when(self.prompt.is_some(), |element| {
                element.child(self.render_prompt_bar())
            })
            .child(self.render_status_bar())
    }
}

impl EntityInputHandler for Shell {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let text = if let Some(prompt) = &self.prompt {
            prompt.buffer.text().to_owned()
        } else if self.editor.mode().is_insert() {
            self.editor.text()
        } else {
            return None;
        };
        let start = byte_from_utf16(&text, range.start);
        let end = byte_from_utf16(&text, range.end).max(start);
        if let Some(adjusted) = adjusted_range {
            *adjusted = start..end;
        }
        Some(text[start..end].to_owned())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        if let Some(prompt) = &self.prompt {
            let text = prompt.buffer.text();
            let cursor = utf16_offset_for_byte(text, prompt.buffer.cursor());
            return Some(UTF16Selection {
                range: cursor..cursor,
                reversed: false,
            });
        }
        if !self.editor.mode().is_insert() {
            return None;
        }
        let info = self.editor.selection();
        let text = self.editor.text();
        if let Some(range) = info.ranges.first() {
            let start = utf16_offset_for_byte(&text, range.start);
            let end = utf16_offset_for_byte(&text, range.end);
            Some(UTF16Selection {
                range: start..end,
                reversed: false,
            })
        } else {
            let cursor = utf16_offset_for_byte(&text, info.cursor);
            Some(UTF16Selection {
                range: cursor..cursor,
                reversed: false,
            })
        }
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        let preview = self.ime_preview.as_ref()?;
        let preview_len = preview.encode_utf16().count();
        if let Some(prompt) = &self.prompt {
            let caret = utf16_offset_for_byte(prompt.buffer.text(), prompt.buffer.cursor());
            Some(caret..caret + preview_len)
        } else if self.editor.mode().is_insert() {
            let text = self.editor.text();
            let caret = utf16_offset_for_byte(&text, self.editor.cursor_offset());
            Some(caret..caret + preview_len)
        } else {
            None
        }
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ime_preview = None;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let had_preview = self.ime_preview.take().is_some();
        if text.is_empty() && range.is_some() && had_preview {
            window.notify_text_input_changed(&self.focus_handle);
            cx.notify();
            return;
        }
        if self.prompt.is_some() {
            let changed = self.prompt.as_mut().is_some_and(|prompt| match range {
                Some(range) => prompt.buffer.replace_utf16_range(range, text),
                None => prompt.buffer.insert(text),
            });
            if changed {
                self.after_prompt_buffer_edit();
                window.notify_text_input_changed(&self.focus_handle);
                window.notify_text_selection_changed(&self.focus_handle);
            }
            cx.notify();
            return;
        }
        if self.editor.mode().is_insert() && !text.is_empty() {
            let normalized = clipboard::normalize_pasted_text(text, self.editor.line_ending());
            self.editor.insert_text(&normalized);
            self.sync_cursor_visible();
            window.notify_text_input_changed(&self.focus_handle);
            window.notify_text_selection_changed(&self.focus_handle);
        }
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _range: Option<Range<usize>>,
        new_text: &str,
        _new_selected_range: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.prompt.is_none() && !self.editor.mode().is_insert() {
            return;
        }
        self.ime_preview = if new_text.is_empty() {
            None
        } else {
            Some(new_text.to_owned())
        };
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        _range_utf16: Range<usize>,
        element_bounds: Bounds<gpui::Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<gpui::Pixels>> {
        Some(element_bounds)
    }

    fn character_index_for_point(
        &mut self,
        _point: Point<gpui::Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }

    fn accepts_text_input(&self, _window: &mut Window, _cx: &mut Context<Self>) -> bool {
        self.prompt.is_some() || self.editor.mode().is_insert()
    }

    fn text_length_utf16(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        if let Some(prompt) = &self.prompt {
            return Some(prompt.buffer.text().encode_utf16().count());
        }
        if self.editor.mode().is_insert() {
            return Some(self.editor.text().encode_utf16().count());
        }
        None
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

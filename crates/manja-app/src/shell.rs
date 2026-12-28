//! GPUI shell view and window setup for Manja.
//!
//! The shell owns the official-GPUI window, focus, the single
//! `manja-editor::Editor`, viewport/scroll state, and the highlight provider
//! hook. Keyboard input is translated through the pure `keymap` table, then
//! either executed on the editor or routed through [`crate::commands`].
//!
//! GPUI 0.3 API shape (verified against the published `gpui` 0.3.0 examples):
//! - Entry point: `gpui_platform::application().run(|cx: &mut App| { ... })`.
//! - Window creation: `cx.open_window(WindowOptions { window_bounds,
//!   titlebar: Some(TitlebarOptions { title: Some("Manja".into()), .. }),
//!   ..Default::default() }, |window, cx| cx.new(|cx| Shell::new(window, cx, editor)))`.
//! - Views implement `Render::render(&mut self, &mut Window, &mut Context<Self>)`.
//! - Key input is read with `Div::on_key_down`; Escape is never bound to quit.
//!   Smoke-trigger Escape dispatches the explicit `Quit` action instead.

use gpui::{
    App, Bounds, Context, FocusHandle, KeyBinding, KeyDownEvent, Keystroke, MouseButton, Render,
    ScrollDelta, ScrollEvent, SharedString, TitlebarOptions, Window, WindowBounds, WindowOptions,
    actions, div, prelude::*, px, rgb, size,
};
use manja_editor::{Command, Editor, EditorError, TextRange, Version};

use crate::{
    commands::{ShellCommand, ShellEffect, ShellModel},
    editor_view::{self, EditorRenderData, LINE_HEIGHT, RenderRow},
    highlight::{HighlightProvider, SyntaxHighlighter, TokenSpan},
    keymap::{self, AppCommand, KeyInput, KeyModifiers},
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

const COLOR_EDITOR_BG: u32 = 0x1e1e1e;
const COLOR_PANEL_BG: u32 = 0x252526;
const COLOR_STATUS_BG: u32 = 0x007acc;
const COLOR_BORDER: u32 = 0x333333;
const COLOR_TEXT: u32 = 0xd4d4d4;
const COLOR_MUTED: u32 = 0x858585;

/// Bind shell keybindings. Ctrl/Cmd+Q quits and Ctrl/Cmd+W closes the window;
/// Escape is intentionally not bound so the editor can handle mode changes.
/// Editor keys (typing, navigation, undo/redo, save) go through `keymap`.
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

/// Root application view.
pub struct Shell {
    model: ShellModel,
    editor: Editor,
    viewport: ViewportState,
    highlight: Box<dyn HighlightProvider>,
    focus_handle: FocusHandle,
    last_window_title: String,
}

impl Shell {
    /// Create the shell view, load its document state, and move focus to it.
    pub fn new(window: &mut Window, cx: &mut Context<Self>, editor: Editor) -> Self {
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        let rows = visible_rows(window);
        let title = view::document_title(editor.path(), editor.is_dirty());
        window.set_window_title(&title);
        Self {
            model: ShellModel::new(),
            editor,
            viewport: ViewportState::new(rows),
            highlight: Box::new(SyntaxHighlighter::new()),
            focus_handle,
            last_window_title: title,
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
        let effect = self.model.apply(command);
        match command {
            ShellCommand::NewDocument => {
                self.editor = Editor::new("");
                self.viewport = ViewportState::new(visible_rows(window));
                self.model.set_status("New untitled document");
            }
            ShellCommand::OpenDocument => {
                self.model.set_status(
                    "Open document is not implemented; pass a file path as the first argument",
                );
            }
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

    fn save_document(&mut self) {
        match self.editor.save() {
            Ok(()) => {
                let label = view::path_label(self.editor.path());
                self.model.set_status(format!("Saved {label}"));
            }
            Err(EditorError::NoPath) => {
                self.model.set_status(
                    "Save skipped: untitled document has no path; pass a path on startup",
                );
            }
            Err(error) => {
                self.model.set_status(format!("Save failed: {error}"));
            }
        }
    }

    fn paste_from_clipboard(&mut self, cx: &mut Context<Self>) {
        let Some(item) = cx.read_from_clipboard() else {
            self.model
                .set_status("Paste skipped: clipboard unavailable");
            return;
        };
        let Some(text) = item.text() else {
            self.model
                .set_status("Paste skipped: clipboard has no text");
            return;
        };
        if text.is_empty() {
            return;
        }
        let normalized = normalize_pasted_text(&text, self.editor.line_ending());
        self.editor.execute(Command::InsertText(normalized));
        self.model.set_status("Pasted clipboard text");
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

    fn handle_key_event(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = key_input_from_keystroke(&event.keystroke);
        let Some(command) = keymap::map_key(self.editor.mode(), &input) else {
            return;
        };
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
        div()
            .id("editor-surface")
            .flex()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .on_scroll(cx.listener(|this, event: &ScrollEvent, _window, cx| {
                this.handle_scroll_event(event, cx);
            }))
            .child(editor_view::editor_view(data))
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
            .child(format!(
                "{}  {}",
                view::path_label(self.editor.path()),
                self.model.status()
            ))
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
        let rows = visible_rows(window);
        let line_count = self.line_count();
        if rows != self.viewport.visible_rows() {
            // Window resize: keep the cursor in view after the height changes.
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
            .child(self.render_status_bar())
    }
}

fn visible_rows(window: &Window) -> usize {
    view::visible_row_count(
        window.viewport_size().height.as_f32(),
        HEADER_HEIGHT + STATUS_HEIGHT,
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

fn normalize_pasted_text(text: &str, line_ending: manja_editor::LineEnding) -> String {
    let lf = text.replace("\r\n", "\n").replace('\r', "\n");
    match line_ending {
        manja_editor::LineEnding::Lf => lf,
        manja_editor::LineEnding::CrLf => lf.replace('\n', "\r\n"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use manja_editor::Mode;

    #[test]
    fn pasted_text_normalizes_to_editor_line_ending() {
        assert_eq!(
            normalize_pasted_text("a\r\nb\rc", manja_editor::LineEnding::Lf),
            "a\nb\nc"
        );
        assert_eq!(
            normalize_pasted_text("a\r\nb\nc", manja_editor::LineEnding::CrLf),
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
}

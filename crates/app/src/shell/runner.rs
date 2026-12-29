use super::*;

/// Root application view.
pub struct Shell {
    pub(super) model: ShellModel,
    pub(super) editor: Editor,
    pub(super) viewport: ViewportState,
    pub(super) highlight: Box<dyn HighlightProvider>,
    pub(super) focus_handle: FocusHandle,
    pub(super) last_window_title: String,
    pub(super) prompt: Option<PromptSession>,
    pub(super) ime_preview: Option<String>,
}

impl Shell {
    /// Creates the shell view, loads the plugin directory into its highlighter,
    /// loads document state, and moves focus to the view.
    pub fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        editor: Editor,
        plugin_dir: PathBuf,
    ) -> Self {
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        let rows = visible_rows(window, 0.0);
        let title = view::document_title(editor.path(), editor.is_dirty());
        window.set_window_title(&title);
        let highlight = SyntaxHighlighter::new(plugin_dir);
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

    /// Explicitly releases the highlighter, active prompt, and shell model
    /// state before the remaining fields are dropped.
    #[allow(dead_code)]
    pub fn destroy(self) {
        let Self {
            model,
            mut highlight,
            prompt,
            ..
        } = self;
        HighlightProvider::reset(&mut *highlight);
        drop(highlight);
        if let Some(prompt) = prompt {
            prompt.destroy();
        }
        model.destroy();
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

    pub(super) fn line_count(&self) -> usize {
        self.editor.line_count().max(1)
    }

    pub(super) fn sync_cursor_visible(&mut self) {
        let cursor_line = self.editor.cursor_position().line;
        let line_count = self.line_count();
        self.viewport.ensure_line_visible(cursor_line, line_count);
        self.viewport.clamp(line_count);
    }

    pub(super) fn scroll_to_offset(&mut self, offset: usize) {
        let line = self.editor.offset_to_position(offset).line;
        let line_count = self.line_count();
        self.viewport.ensure_line_visible(line, line_count);
        self.viewport.clamp(line_count);
    }

    pub(super) fn open_find_prompt(&mut self) {
        if self.prompt.is_some() {
            return;
        }
        self.ime_preview = None;
        let prior_selection = SelectionSnapshot::capture(&self.editor);
        self.prompt = Some(PromptSession::new(
            PromptKind::Find,
            PromptBuffer::new(),
            Some(FindSession::new(
                true,
                FindResults::empty(),
                prior_selection,
                false,
            )),
        ));
        self.model
            .set_status("Find: type query (Enter next, Shift+Enter previous, Esc cancel)");
    }

    pub(super) fn open_save_as_prompt(&mut self) {
        if self.prompt.is_some() {
            return;
        }
        self.ime_preview = None;
        let initial = self
            .editor
            .path()
            .map(|path| path.display().to_string())
            .unwrap_or_default();
        self.prompt = Some(PromptSession::new(
            PromptKind::SaveAs,
            PromptBuffer::from_text(initial),
            None,
        ));
        self.model
            .set_status("Save as: type path (Enter save, Esc cancel)");
    }

    pub(super) fn open_open_prompt(&mut self) {
        if self.prompt.is_some() {
            return;
        }
        self.ime_preview = None;
        self.prompt = Some(PromptSession::new(
            PromptKind::Open,
            PromptBuffer::new(),
            None,
        ));
        self.model
            .set_status("Open: type path (Enter open, Esc cancel)");
    }

    pub(super) fn refresh_find_after_edit(&mut self) {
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

    pub(super) fn after_prompt_buffer_edit(&mut self) {
        if let Some(prompt) = self.prompt.as_ref()
            && prompt.kind == PromptKind::Find
        {
            self.refresh_find_after_edit();
        }
    }

    pub(super) fn find_step(&mut self, reverse: bool) {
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

    pub(super) fn cancel_prompt(&mut self) {
        let Some(prompt) = self.prompt.take() else {
            return;
        };
        self.ime_preview = None;
        let title: &'static str = prompt.kind.into();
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

    pub(super) fn submit_prompt(
        &mut self,
        reverse: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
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

    pub(super) fn save_document(&mut self) {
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

    pub(super) fn copy_selection(&mut self, cx: &mut Context<Self>) {
        let result = {
            let mut clipboard = GpuiClipboard::new(cx);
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

    pub(super) fn cut_selection(&mut self, cx: &mut Context<Self>) {
        let result = {
            let mut clipboard = GpuiClipboard::new(cx);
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

    pub(super) fn paste_from_clipboard(&mut self, cx: &mut Context<Self>) {
        let result = {
            let mut clipboard = GpuiClipboard::new(cx);
            clipboard::paste(&mut self.editor, &mut clipboard)
        };
        let status = match result {
            Ok(_) => String::from("Pasted clipboard text"),
            Err(failure) => clipboard_failure_status("Paste", failure),
        };
        self.model.set_status(status);
    }

    pub(super) fn paste_into_prompt(&mut self, cx: &mut Context<Self>) {
        let read = {
            let mut clipboard = GpuiClipboard::new(cx);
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

    pub(super) fn apply_key_command(
        &mut self,
        command: AppCommand,
        cx: &mut Context<Self>,
    ) -> bool {
        match command {
            command @ (AppCommand::Editor(_) | AppCommand::AppendAfterCursor) => {
                command.execute_on_editor(&mut self.editor);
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

    pub(super) fn handle_prompt_key(
        &mut self,
        input: &KeyInput,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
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

    pub(super) fn handle_key_event(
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
        let Some(command) = keymap::Keymap::map(self.editor.mode(), &input) else {
            return;
        };
        self.ime_preview = None;
        if self.apply_key_command(command, cx) {
            cx.stop_propagation();
            cx.notify();
        }
    }

    pub(super) fn handle_scroll_event(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        // GPUI reports wheel-down as negative y; positive lines scroll down.
        let lines_down = match event.delta {
            ScrollDelta::Lines(delta) => -delta.y,
            ScrollDelta::Pixels(delta) => -delta.y.as_f32() / LINE_HEIGHT,
        };
        let line_count = self.line_count();
        self.viewport.scroll_by_lines(lines_down, line_count);
        cx.notify();
    }

    pub(super) fn render_data(&mut self, window: &Window) -> EditorRenderData {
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
                RenderRow::new(line.line, line.text.into_owned(), line.range.start, spans)
            })
            .collect();
        EditorRenderData::new(
            self.viewport.first_line(),
            cursor.line,
            cursor.byte_column,
            selection_ranges,
            search_ranges,
            rows,
            self.focus_handle.is_focused(window),
        )
    }

    pub(super) fn render_header(&self) -> impl IntoElement {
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

    pub(super) fn render_editor_surface(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let data = self.render_data(window);
        let input = EditorInput::new(self.focus_handle.clone(), cx.entity());
        div()
            .id("editor-surface")
            .flex()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .on_scroll(cx.listener(|this, event: &ScrollEvent, _window, cx| {
                this.handle_scroll_event(event, cx);
            }))
            .child(editorview::editor_view(data, Some(input)))
    }

    pub(super) fn render_palette(&self) -> impl IntoElement {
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

    pub(super) fn prompt_bar_text(&self) -> String {
        let Some(prompt) = &self.prompt else {
            return String::new();
        };
        let display = prompt
            .buffer
            .display_with_caret(self.ime_preview.as_deref());
        let title: &'static str = prompt.kind.into();
        let mut label = format!("{title}: {display}");
        if let Some(find) = &prompt.find {
            let current = find.results.current_ordinal().unwrap_or(0);
            let total = find.results.len();
            let case = if find.case_sensitive { "Aa" } else { "aa" };
            label.push_str(&format!("  [{current}/{total}]  [{case}]"));
        }
        label
    }

    pub(super) fn render_prompt_bar(&self) -> impl IntoElement {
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

    pub(super) fn status_left_text(&self) -> String {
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

    pub(super) fn render_status_bar(&self) -> impl IntoElement {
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

//! Pure viewport, scroll, and status formatting logic for the app.
//!
//! No GPUI types appear here so scroll adjustment, resize behavior, and status
//! strings are unit-testable without opening a window.

use std::path::Path;

use manja_editor::{Editor, Mode, Viewport};

/// Number of extra logical lines requested around the visible window.
pub const OVERSCAN_LINES: usize = 2;

/// First visible logical line and virtual scrolling state.
#[derive(Clone, Debug, PartialEq)]
pub struct ViewportState {
    first_line: usize,
    visible_rows: usize,
    overscan: usize,
    wheel_remainder: f32,
}

impl ViewportState {
    /// Creates a viewport showing `visible_rows` lines from line zero.
    pub fn new(visible_rows: usize) -> Self {
        Self {
            first_line: 0,
            visible_rows: visible_rows.max(1),
            overscan: OVERSCAN_LINES,
            wheel_remainder: 0.0,
        }
    }

    /// First visible logical line (the line painted at the top of the editor).
    pub fn first_line(&self) -> usize {
        self.first_line
    }

    /// Number of whole lines that fit in the editor surface.
    pub fn visible_rows(&self) -> usize {
        self.visible_rows
    }

    /// Largest valid first visible line for a document with `line_count` lines.
    pub fn max_first_line(&self, line_count: usize) -> usize {
        line_count.max(1).saturating_sub(self.visible_rows)
    }

    /// Clamps `first_line` to the document and viewport height.
    pub fn clamp(&mut self, line_count: usize) {
        self.first_line = self.first_line.min(self.max_first_line(line_count));
    }

    /// Scrolls so `line` is inside the visible window.
    pub fn ensure_line_visible(&mut self, line: usize, line_count: usize) {
        if line < self.first_line {
            self.first_line = line;
        } else if line >= self.first_line.saturating_add(self.visible_rows) {
            self.first_line = line.saturating_add(1).saturating_sub(self.visible_rows);
        }
        self.clamp(line_count);
    }

    /// Scrolls by a signed number of lines, clamped to the document.
    pub fn scroll_lines(&mut self, delta: i64, line_count: usize) {
        let max = self.max_first_line(line_count) as i64;
        let target = self.first_line as i64 + delta;
        self.first_line = target.clamp(0, max) as usize;
    }

    /// Scrolls by fractional lines from a wheel/trackpad gesture.
    ///
    /// Positive `lines_down` scrolls toward later lines. Fractional deltas are
    /// accumulated until they cross a whole line.
    pub fn scroll_by_lines(&mut self, lines_down: f32, line_count: usize) {
        if !lines_down.is_finite() {
            return;
        }
        let total = self.wheel_remainder + lines_down;
        let whole = total.round();
        self.wheel_remainder = total - whole;
        if whole != 0.0 {
            self.scroll_lines(whole as i64, line_count);
        }
    }

    /// Scrolls by a page in `direction` (`-1` up, `1` down).
    pub fn scroll_page(&mut self, direction: i32, line_count: usize) {
        let step = self.visible_rows.saturating_sub(1).max(1) as i64;
        let delta = step.saturating_mul(i64::from(direction.signum()));
        self.scroll_lines(delta, line_count);
    }

    /// Updates the viewport height after a window resize and keeps the cursor visible.
    pub fn resize(&mut self, visible_rows: usize, line_count: usize, cursor_line: usize) {
        self.visible_rows = visible_rows.max(1);
        self.clamp(line_count);
        self.ensure_line_visible(cursor_line, line_count);
    }

    /// Builds the `Viewport` request passed to `Editor::visible_lines`.
    ///
    /// The request includes overscan above and below the visible window.
    pub fn render_viewport(&self, line_count: usize) -> Viewport {
        let start = self.first_line.saturating_sub(self.overscan);
        let count = self.visible_rows.saturating_add(self.overscan * 2);
        let clamped_start = start.min(line_count.max(1).saturating_sub(1));
        Viewport::new(clamped_start, count)
    }
}

/// Number of whole editor rows that fit for a window content height.
pub fn visible_row_count(
    viewport_height_px: f32,
    chrome_height_px: f32,
    line_height_px: f32,
) -> usize {
    if line_height_px <= 0.0 {
        return 1;
    }
    let available = (viewport_height_px - chrome_height_px).max(0.0);
    ((available / line_height_px).floor() as usize).max(1)
}

/// Display label for the document path, or `untitled` when unsaved.
pub fn path_label(path: Option<&Path>) -> String {
    match path {
        Some(path) => path.display().to_string(),
        None => String::from("untitled"),
    }
}

/// Header label combining the document path and modified/clean state.
pub fn document_label(path: Option<&Path>, dirty: bool) -> String {
    format!(
        "{} [{}]",
        path_label(path),
        if dirty { "modified" } else { "clean" }
    )
}

/// Window title combining the document label with the app name.
pub fn document_title(path: Option<&Path>, dirty: bool) -> String {
    format!("{} - Manja", document_label(path, dirty))
}

/// Short mode label for the status bar.
pub fn mode_label(mode: Mode) -> &'static str {
    match mode {
        Mode::Normal => "NORMAL",
        Mode::Insert => "INSERT",
        Mode::Visual(manja_editor::VisualMode::Character) => "VISUAL",
        Mode::Visual(manja_editor::VisualMode::Linewise) => "V-LINE",
        Mode::Visual(manja_editor::VisualMode::Blockwise) => "V-BLOCK",
    }
}

/// Converts a UTF-8 byte column to a 1-based character column.
pub fn character_column(line_text: &str, byte_column: usize) -> usize {
    let mut end = byte_column.min(line_text.len());
    while end > 0 && !line_text.is_char_boundary(end) {
        end -= 1;
    }
    line_text[..end].chars().count() + 1
}

/// Formats the cursor position as `Ln N, Col M` (both 1-based).
pub fn cursor_status(editor: &Editor) -> String {
    let position = editor.cursor_position();
    let line_text = editor
        .line(position.line)
        .map(|line| line.text.into_owned())
        .unwrap_or_default();
    let column = character_column(&line_text, position.byte_column);
    format!("Ln {}, Col {}", position.line + 1, column)
}

/// Status bar summary for the right side: mode, cursor, version, and dirtiness.
pub fn status_right(editor: &Editor) -> String {
    format!(
        "{}  {}  v{}  {}",
        mode_label(editor.mode()),
        cursor_status(editor),
        editor.version(),
        if editor.is_dirty() {
            "modified"
        } else {
            "clean"
        }
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use manja_editor::Motion;

    #[test]
    fn viewport_requests_visible_lines_plus_overscan() {
        let viewport = ViewportState::new(5);
        assert_eq!(viewport.first_line(), 0);
        assert_eq!(viewport.visible_rows(), 5);
        assert_eq!(
            viewport.render_viewport(100),
            Viewport::new(0, 5 + OVERSCAN_LINES * 2)
        );

        let mut scrolled = ViewportState::new(5);
        scrolled.scroll_lines(10, 100);
        assert_eq!(scrolled.first_line(), 10);
        assert_eq!(scrolled.render_viewport(100), Viewport::new(8, 9));
    }

    #[test]
    fn cursor_movement_adjusts_scroll_and_clamps() {
        let mut viewport = ViewportState::new(5);
        viewport.ensure_line_visible(10, 100);
        assert_eq!(viewport.first_line(), 6);

        viewport.ensure_line_visible(4, 100);
        assert_eq!(viewport.first_line(), 4);

        viewport.ensure_line_visible(2, 100);
        assert_eq!(viewport.first_line(), 2);

        viewport.ensure_line_visible(2, 100);
        assert_eq!(viewport.first_line(), 2);

        viewport.scroll_lines(1_000, 100);
        assert_eq!(viewport.first_line(), 95);
        viewport.scroll_lines(-1_000, 100);
        assert_eq!(viewport.first_line(), 0);

        // Empty/single-line documents still clamp at line zero.
        viewport.scroll_lines(5, 1);
        assert_eq!(viewport.first_line(), 0);
        viewport.ensure_line_visible(0, 1);
        assert_eq!(viewport.render_viewport(1), Viewport::new(0, 9));
    }

    #[test]
    fn wheel_scroll_accumulates_fractional_lines() {
        let mut viewport = ViewportState::new(10);
        viewport.scroll_by_lines(0.4, 100);
        assert_eq!(viewport.first_line(), 0);
        viewport.scroll_by_lines(0.7, 100);
        assert_eq!(viewport.first_line(), 1);
        viewport.scroll_by_lines(-1.0, 100);
        assert_eq!(viewport.first_line(), 0);
        viewport.scroll_by_lines(f32::NAN, 100);
        assert_eq!(viewport.first_line(), 0);
    }

    #[test]
    fn page_scroll_and_resize_adjust_viewport() {
        let mut viewport = ViewportState::new(10);
        viewport.scroll_page(1, 100);
        assert_eq!(viewport.first_line(), 9);
        viewport.scroll_page(-1, 100);
        assert_eq!(viewport.first_line(), 0);

        viewport.scroll_lines(20, 100);
        assert_eq!(viewport.first_line(), 20);
        viewport.resize(4, 100, 24);
        assert_eq!(viewport.first_line(), 21);
        assert_eq!(viewport.visible_rows(), 4);
        viewport.resize(20, 100, 24);
        assert_eq!(viewport.first_line(), 21);
        viewport.resize(20, 100, 1);
        assert_eq!(viewport.first_line(), 1);
    }

    #[test]
    fn visible_row_count_handles_tiny_windows() {
        assert_eq!(visible_row_count(800.0, 60.0, 20.0), 37);
        assert_eq!(visible_row_count(10.0, 60.0, 20.0), 1);
        assert_eq!(visible_row_count(100.0, 0.0, 0.0), 1);
    }

    #[test]
    fn path_and_title_formatting() {
        assert_eq!(path_label(None), "untitled");
        assert_eq!(path_label(Some(Path::new("/tmp/demo.rs"))), "/tmp/demo.rs");
        assert_eq!(document_label(None, false), "untitled [clean]");
        assert_eq!(
            document_label(Some(Path::new("/tmp/demo.rs")), true),
            "/tmp/demo.rs [modified]"
        );
        assert_eq!(document_title(None, false), "untitled [clean] - Manja");
        assert_eq!(
            document_title(Some(Path::new("/tmp/demo.rs")), true),
            "/tmp/demo.rs [modified] - Manja"
        );
    }

    #[test]
    fn cursor_and_status_formatting_handles_empty_and_unicode_lines() {
        let editor = Editor::new("");
        assert_eq!(cursor_status(&editor), "Ln 1, Col 1");
        assert_eq!(status_right(&editor), "NORMAL  Ln 1, Col 1  v0  clean");

        let mut editor = Editor::new("é😀\nabc");
        editor.set_mode(Mode::Insert);
        editor.set_cursor(6);
        assert_eq!(editor.cursor_position().line, 0);
        assert_eq!(editor.cursor_position().byte_column, 6);
        assert_eq!(cursor_status(&editor), "Ln 1, Col 3");

        editor.move_cursor(Motion::Down, 1, false);
        assert_eq!(cursor_status(&editor), "Ln 2, Col 3");
        assert_eq!(mode_label(Mode::Insert), "INSERT");
        assert_eq!(
            mode_label(Mode::Visual(manja_editor::VisualMode::Blockwise)),
            "V-BLOCK"
        );

        editor.insert_text("!");
        assert_eq!(cursor_status(&editor), "Ln 2, Col 4");
        assert!(status_right(&editor).contains("v1"));
        assert!(status_right(&editor).ends_with("modified"));
    }
}

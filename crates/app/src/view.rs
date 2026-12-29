//! Pure viewport, scroll, and status formatting logic for the app.
//!
//! No GPUI types appear here so scroll adjustment, resize behavior, and status
//! strings are unit-testable without opening a window.

use std::path::Path;

use editor::{Editor, Mode, Viewport};

use crate::consts::OVERSCAN_LINES;

#[cfg(test)]
#[path = "../tests/view.rs"]
mod tests;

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

    /// Drops this value-only viewport state.
    #[allow(dead_code)]
    pub fn destroy(self) {
        let _ = self;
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
        Mode::Visual(editor::VisualMode::Character) => "VISUAL",
        Mode::Visual(editor::VisualMode::Linewise) => "V-LINE",
        Mode::Visual(editor::VisualMode::Blockwise) => "V-BLOCK",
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

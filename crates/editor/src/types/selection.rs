use super::*;

/// Snapshot of selection state for rendering and keymap decisions.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SelectionInfo {
    /// Current editing mode.
    pub mode: Mode,
    /// Active cursor byte offset.
    pub cursor: usize,
    /// Visual anchor byte offset, when in visual mode.
    pub anchor: Option<usize>,
    /// Non-empty selection ranges to highlight, normalized and ordered.
    pub ranges: Vec<TextRange>,
    /// One cursor position per selection region.
    pub carets: Vec<usize>,
}

impl SelectionInfo {
    /// Creates selection state from its components.
    pub fn new(
        mode: Mode,
        cursor: usize,
        anchor: Option<usize>,
        ranges: Vec<TextRange>,
        carets: Vec<usize>,
    ) -> Self {
        Self {
            mode,
            cursor,
            anchor,
            ranges,
            carets,
        }
    }

    /// Returns `true` when at least one non-empty range is selected.
    pub fn has_selection(&self) -> bool {
        !self.ranges.is_empty()
    }

    /// Releases selection range and caret storage.
    pub fn destroy(mut self) {
        self.ranges.clear();
        self.carets.clear();
    }
}

use std::ops::Range;

use editor::{Editor, Version};

use super::TokenSpan;

/// Source of semantic highlight spans for visible lines.
///
/// [`HighlightProvider::prepare`] runs once per frame before visible rows are
/// highlighted. [`HighlightProvider::spans`] then returns non-overlapping spans
/// relative to one line's text.
pub trait HighlightProvider {
    /// Prepares state for the frame and the byte range covered by visible rows.
    fn prepare(&mut self, _editor: &Editor, _visible_range: Range<usize>) {}

    /// Clears document-specific state while retaining owned host services.
    fn reset(&mut self) {}

    /// Returns semantic spans for one visible line.
    fn spans(
        &self,
        version: Version,
        line: usize,
        content_start: usize,
        text: &str,
    ) -> Vec<TokenSpan>;
}

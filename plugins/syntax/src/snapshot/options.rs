use super::*;

/// Options controlling snapshot construction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotOptions {
    /// Byte range to highlight. `None` highlights the whole document.
    /// Large files should pass the visible range with [`SnapshotOptions::visible`].
    pub highlight_range: Option<Range<usize>>,
    /// Compute indentation-based folds.
    pub folds: bool,
    /// Compute outline entries from the tags query when available.
    pub outline: bool,
}

impl Default for SnapshotOptions {
    fn default() -> Self {
        Self::full()
    }
}

impl SnapshotOptions {
    /// Creates snapshot options from explicit fields.
    pub fn new(highlight_range: Option<Range<usize>>, folds: bool, outline: bool) -> Self {
        Self {
            highlight_range,
            folds,
            outline,
        }
    }

    /// Highlights the whole document and computes folds and outline.
    pub fn full() -> Self {
        Self::new(None, true, true)
    }

    /// Highlights only `range` and skips whole-document folds and outline.
    pub fn visible(range: Range<usize>) -> Self {
        Self::new(Some(range), false, false)
    }

    /// Releases this options value.
    pub fn destroy(self) {}

    /// Sets the highlight byte range.
    pub fn with_highlight_range(mut self, range: Option<Range<usize>>) -> Self {
        self.highlight_range = range;
        self
    }

    /// Enables or disables indentation folds.
    pub fn with_folds(mut self, folds: bool) -> Self {
        self.folds = folds;
        self
    }

    /// Enables or disables outline extraction.
    pub fn with_outline(mut self, outline: bool) -> Self {
        self.outline = outline;
        self
    }
}

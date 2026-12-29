use super::*;

/// A byte range in the document.
///
/// Offsets are UTF-8 byte offsets, matching the rope and syntax interfaces.
/// Ranges produced by this crate are normalized so `start <= end`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TextRange {
    /// Inclusive start byte offset.
    pub start: usize,
    /// Exclusive end byte offset.
    pub end: usize,
}

impl TextRange {
    /// Creates an ordered range from two endpoints.
    pub fn new(start: usize, end: usize) -> Self {
        if start <= end {
            Self { start, end }
        } else {
            Self {
                start: end,
                end: start,
            }
        }
    }

    /// Creates an empty range at `offset`.
    pub const fn caret(offset: usize) -> Self {
        Self {
            start: offset,
            end: offset,
        }
    }

    /// Returns whether the range is empty.
    pub const fn is_empty(self) -> bool {
        self.start >= self.end
    }

    /// Returns the number of bytes covered by the range.
    pub const fn len(self) -> usize {
        self.end.saturating_sub(self.start)
    }

    /// Returns the range as a standard library range.
    pub const fn as_range(self) -> Range<usize> {
        self.start..self.end
    }

    /// Releases the range; it is a plain value.
    pub fn destroy(self) {
        let _ = self;
    }
}

impl From<Range<usize>> for TextRange {
    fn from(range: Range<usize>) -> Self {
        Self::new(range.start, range.end)
    }
}

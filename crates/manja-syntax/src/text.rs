use std::borrow::Cow;
use std::ops::Range;

use floem_rope::Rope;

/// A row/column position. Columns count UTF-8 bytes, matching tree-sitter's
/// `Point` for UTF-8 input.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LineColumn {
    /// Zero-based line (row) index.
    pub row: usize,
    /// Zero-based byte column within the row.
    pub column: usize,
}

impl LineColumn {
    /// Creates a new line/column position.
    pub const fn new(row: usize, column: usize) -> Self {
        Self { row, column }
    }

    pub(crate) const fn to_point(self) -> tree_sitter::Point {
        tree_sitter::Point::new(self.row, self.column)
    }
}

/// Read-only text view consumed by the syntax stack.
///
/// Implementations must be immutable for the duration of a call and must be
/// safe to share between threads. `manja-syntax` never keeps a
/// `TextSnapshot`; the editor remains the sole owner of document bytes. The
/// trait is implemented for `str`, `String`, and `floem_rope::Rope`.
pub trait TextSnapshot: Send + Sync {
    /// Length in UTF-8 bytes.
    fn len(&self) -> usize;

    /// Returns true when the text is empty.
    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Returns text in `range`, borrowing when the backing storage is
    /// contiguous.
    ///
    /// # Panics
    ///
    /// May panic if `range` is out of bounds or does not fall on UTF-8
    /// character boundaries. Callers in this crate validate ranges first.
    fn slice_to_cow(&self, range: Range<usize>) -> Cow<'_, str>;

    /// Returns true if `offset` is a valid UTF-8 character boundary in
    /// `0..=len`.
    fn is_char_boundary(&self, offset: usize) -> bool;

    /// Converts a byte offset into a row and byte column, clamping to the end
    /// of the text.
    fn point_at(&self, byte_offset: usize) -> LineColumn;
}

impl TextSnapshot for str {
    fn len(&self) -> usize {
        str::len(self)
    }

    fn slice_to_cow(&self, range: Range<usize>) -> Cow<'_, str> {
        Cow::Borrowed(&self[range])
    }

    fn is_char_boundary(&self, offset: usize) -> bool {
        offset <= str::len(self) && str::is_char_boundary(self, offset)
    }

    fn point_at(&self, byte_offset: usize) -> LineColumn {
        let offset = byte_offset.min(str::len(self));
        let mut row = 0;
        let mut line_start = 0;
        for (index, byte) in self.as_bytes()[..offset].iter().enumerate() {
            if *byte == b'\n' {
                row += 1;
                line_start = index + 1;
            }
        }
        LineColumn::new(row, offset - line_start)
    }
}

impl TextSnapshot for String {
    fn len(&self) -> usize {
        self.as_str().len()
    }

    fn slice_to_cow(&self, range: Range<usize>) -> Cow<'_, str> {
        Cow::Borrowed(&self.as_str()[range])
    }

    fn is_char_boundary(&self, offset: usize) -> bool {
        self.as_str().is_char_boundary(offset)
    }

    fn point_at(&self, byte_offset: usize) -> LineColumn {
        self.as_str().point_at(byte_offset)
    }
}

impl TextSnapshot for Rope {
    fn len(&self) -> usize {
        Rope::len(self)
    }

    fn slice_to_cow(&self, range: Range<usize>) -> Cow<'_, str> {
        Rope::slice_to_cow(self, range)
    }

    fn is_char_boundary(&self, offset: usize) -> bool {
        offset <= Rope::len(self) && self.is_codepoint_boundary(offset)
    }

    fn point_at(&self, byte_offset: usize) -> LineColumn {
        let offset = byte_offset.min(Rope::len(self));
        let row = self.line_of_offset(offset);
        let line_start = self.offset_of_line(row);
        LineColumn::new(row, offset - line_start)
    }
}

/// Validates `range` against `len`, including UTF-8 boundaries when a text
/// snapshot is available.
pub(crate) fn validate_range<T: TextSnapshot + ?Sized>(
    range: &Range<usize>,
    text: &T,
) -> Result<(), crate::SyntaxError> {
    let len = text.len();
    if range.start > range.end || range.end > len || !text.is_char_boundary(range.start) {
        return Err(crate::SyntaxError::InvalidRange {
            start: range.start,
            end: range.end,
            len,
        });
    }
    if range.start < range.end && !text.is_char_boundary(range.end) {
        return Err(crate::SyntaxError::InvalidRange {
            start: range.start,
            end: range.end,
            len,
        });
    }
    Ok(())
}

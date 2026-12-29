use std::borrow::Cow;
use std::ops::Range;

use floem_rope::Rope;
use tree_sitter::Node;

use crate::SyntaxError;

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
/// safe to share between threads. `syntax` never keeps a
/// `TextSnapshot`; the editor or plugin host remains the sole owner of
/// document bytes. The trait is implemented for `str`, `String`,
/// `floem_rope::Rope`, and the host-backed document view used by the FFI
/// service.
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

/// Internal convenience methods shared by syntax queries and edit handling.
pub(crate) trait TextSnapshotExt: TextSnapshot {
    /// Validates that `range` is ordered, inside the document, and on UTF-8
    /// character boundaries.
    fn validate_range(&self, range: &Range<usize>) -> Result<(), SyntaxError> {
        let len = self.len();
        if range.start > range.end || range.end > len || !self.is_char_boundary(range.start) {
            return Err(SyntaxError::InvalidRange {
                start: range.start,
                end: range.end,
                len,
            });
        }
        if range.start < range.end && !self.is_char_boundary(range.end) {
            return Err(SyntaxError::InvalidRange {
                start: range.start,
                end: range.end,
                len,
            });
        }
        Ok(())
    }

    /// Returns the UTF-8 bytes covered by `node`, or an empty vector when the
    /// node range is outside the snapshot or not on character boundaries.
    fn node_bytes(&self, node: Node<'_>) -> Vec<u8> {
        let range = node.byte_range();
        let len = self.len();
        if range.start <= range.end
            && range.end <= len
            && self.is_char_boundary(range.start)
            && self.is_char_boundary(range.end)
        {
            self.slice_to_cow(range).into_owned().into_bytes()
        } else {
            Vec::new()
        }
    }

    /// Returns the trimmed text covered by `node`.
    fn node_text_trimmed(&self, node: Node<'_>) -> String {
        let range = node.byte_range();
        let len = self.len();
        if range.start > range.end
            || range.end > len
            || !self.is_char_boundary(range.start)
            || !self.is_char_boundary(range.end)
        {
            return String::new();
        }
        self.slice_to_cow(range).trim().to_owned()
    }
}

impl<T: TextSnapshot + ?Sized> TextSnapshotExt for T {}

/// Text provider adapter that lets tree-sitter queries read node text from any
/// [`TextSnapshot`] in chunks without copying the whole document.
pub(crate) struct NodeTextProvider<'a, T: TextSnapshot + ?Sized> {
    pub(super) text: &'a T,
}

impl<'a, T: TextSnapshot + ?Sized> NodeTextProvider<'a, T> {
    /// Creates a node-text provider over `text`.
    pub(crate) fn new(text: &'a T) -> Self {
        Self { text }
    }
}

impl<T: TextSnapshot + ?Sized> tree_sitter::TextProvider<Vec<u8>> for NodeTextProvider<'_, T> {
    type I = std::iter::Once<Vec<u8>>;

    fn text(&mut self, node: Node) -> Self::I {
        std::iter::once(self.text.node_bytes(node))
    }
}

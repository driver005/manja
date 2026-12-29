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

    /// Releases this value wrapper.
    pub const fn destroy(self) {}

    pub(crate) const fn to_point(self) -> tree_sitter::Point {
        tree_sitter::Point::new(self.row, self.column)
    }
}

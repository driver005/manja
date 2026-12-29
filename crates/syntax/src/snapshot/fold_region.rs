/// A foldable line range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct FoldRegion {
    /// Start byte of the header line.
    pub start_byte: usize,
    /// End byte of the folded region (start of the dedented line or EOF).
    pub end_byte: usize,
    /// Zero-based header row.
    pub start_row: usize,
    /// Zero-based last folded row.
    pub end_row: usize,
}

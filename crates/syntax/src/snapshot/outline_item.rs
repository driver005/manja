/// One outline entry derived from a language's tags query.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct OutlineItem {
    /// Symbol name.
    pub name: String,
    /// Symbol kind without the `definition.` prefix, for example `function`.
    pub kind: String,
    /// Start byte of the defining node.
    pub start_byte: usize,
    /// End byte of the defining node.
    pub end_byte: usize,
    /// Zero-based start row.
    pub start_row: usize,
    /// Zero-based end row.
    pub end_row: usize,
}

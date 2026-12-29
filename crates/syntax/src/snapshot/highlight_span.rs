use super::*;

/// A highlighted byte range carrying a semantic highlight identifier.
///
/// Spans never contain colors or theme attributes. Resolve the identifier to a
/// semantic capture name with [`HighlightSet::name`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HighlightSpan {
    /// Start byte, inclusive.
    pub start_byte: usize,
    /// End byte, exclusive.
    pub end_byte: usize,
    /// Semantic highlight identifier into the owning set's name table.
    pub highlight: HighlightId,
}

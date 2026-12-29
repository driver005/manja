//! Type-only definitions for syntax snapshots.

use super::*;

/// Semantic highlight identifier local to a [`HighlightSet`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HighlightId(pub u32);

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

pub(super) struct SnapshotInner {
    pub(super) version: u64,
    pub(super) language_id: String,
    pub(super) text_len: usize,
    pub(super) has_errors: bool,
    pub(super) runtime: Arc<LanguageRuntime>,
    pub(super) resolver: Arc<dyn RuntimeResolver>,
    pub(super) tree: Tree,
    pub(super) highlights: HighlightSet,
    pub(super) folds: Vec<FoldRegion>,
    pub(super) outline: Vec<OutlineItem>,
}

//! Crate-wide type definitions.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, Mutex};

use abi::ManjaPluginDescriptorV1;
use tree_sitter::Tree;

use crate::host::HostBinding;
use crate::plugin::FfiSession;
use crate::runtime::{LanguageRuntime, RuntimeResolver};
use crate::snapshot::HighlightSet;

pub(crate) struct ScannedLine {
    pub(crate) start_byte: usize,
    pub(crate) indent: usize,
    pub(crate) blank: bool,
    pub(crate) row: usize,
}

pub(crate) struct OpenLine {
    pub(crate) indent: usize,
    pub(crate) row: usize,
    pub(crate) start_byte: usize,
}

pub(crate) struct InjectionJob {
    pub(crate) language: String,
    pub(crate) ranges: Vec<tree_sitter::Range>,
    pub(crate) visible_range: Range<usize>,
}

pub(crate) struct CoreState {
    pub(crate) active_host: Option<HostBinding>,
    pub(crate) sessions: HashMap<u64, Arc<Mutex<FfiSession>>>,
    pub(crate) next_session: u64,
}

/// Wrapper making the immutable descriptor shareable as a static.
#[repr(transparent)]
pub(crate) struct PluginDescriptorStorage(pub(crate) ManjaPluginDescriptorV1);

unsafe impl Sync for PluginDescriptorStorage {}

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

pub(crate) struct SnapshotInner {
    pub(crate) version: u64,
    pub(crate) language_id: String,
    pub(crate) text_len: usize,
    pub(crate) has_errors: bool,
    pub(crate) runtime: Arc<LanguageRuntime>,
    pub(crate) resolver: Arc<dyn RuntimeResolver>,
    pub(crate) tree: Tree,
    pub(crate) highlights: HighlightSet,
    pub(crate) folds: Vec<FoldRegion>,
    pub(crate) outline: Vec<OutlineItem>,
}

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

pub(crate) struct ScannedLine {
    pub(crate) start_byte: usize,
    pub(crate) indent: usize,
    pub(crate) blank: bool,
    pub(crate) row: usize,
}

impl ScannedLine {
    /// Creates one scanned line description.
    pub(crate) const fn new(start_byte: usize, indent: usize, blank: bool, row: usize) -> Self {
        Self {
            start_byte,
            indent,
            blank,
            row,
        }
    }

    #[allow(dead_code)]
    /// Releases this value wrapper.
    pub(crate) const fn destroy(self) {}
}

pub(crate) struct OpenLine {
    pub(crate) indent: usize,
    pub(crate) row: usize,
    pub(crate) start_byte: usize,
}

impl OpenLine {
    /// Creates one open indentation line.
    pub(crate) const fn new(indent: usize, row: usize, start_byte: usize) -> Self {
        Self {
            indent,
            row,
            start_byte,
        }
    }

    #[allow(dead_code)]
    /// Releases this value wrapper.
    pub(crate) const fn destroy(self) {}
}

pub(crate) struct InjectionJob {
    pub(crate) language: String,
    pub(crate) ranges: Vec<tree_sitter::Range>,
    pub(crate) visible_range: Range<usize>,
}

impl InjectionJob {
    /// Creates one injection parse job.
    pub(crate) fn new(
        language: String,
        ranges: Vec<tree_sitter::Range>,
        visible_range: Range<usize>,
    ) -> Self {
        Self {
            language,
            ranges,
            visible_range,
        }
    }

    #[allow(dead_code)]
    /// Releases this injection job's owned buffers.
    pub(crate) fn destroy(self) {
        let Self {
            mut ranges,
            visible_range: _,
            language: _,
        } = self;
        ranges.clear();
    }
}

pub(crate) struct CoreState {
    pub(crate) active_host: Option<HostBinding>,
    pub(crate) sessions: HashMap<u64, Arc<Mutex<FfiSession>>>,
    pub(crate) next_session: u64,
}

impl CoreState {
    /// Creates empty plugin state.
    pub(crate) fn new() -> Self {
        Self {
            active_host: None,
            sessions: HashMap::new(),
            next_session: 1,
        }
    }

    #[allow(dead_code)]
    /// Clears all sessions and releases stored host/session state.
    pub(crate) fn destroy(self) {
        let Self { mut sessions, .. } = self;
        sessions.clear();
    }
}

/// Wrapper making the immutable descriptor shareable as a static.
#[repr(transparent)]
pub(crate) struct PluginDescriptorStorage(pub(crate) ManjaPluginDescriptorV1);

unsafe impl Sync for PluginDescriptorStorage {}

impl PluginDescriptorStorage {
    /// Wraps an immutable plugin descriptor for static storage.
    pub(crate) const fn new(value: ManjaPluginDescriptorV1) -> Self {
        Self(value)
    }

    #[allow(dead_code)]
    /// Releases this static descriptor wrapper.
    pub(crate) const fn destroy(self) {}
}

/// Semantic highlight identifier local to a [`HighlightSet`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HighlightId(pub u32);

impl HighlightId {
    /// Creates a highlight identifier from its raw index.
    pub const fn new(value: u32) -> Self {
        Self(value)
    }

    /// Releases this value wrapper.
    pub const fn destroy(self) {}
}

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

impl HighlightSpan {
    /// Creates a highlighted byte range.
    pub const fn new(start_byte: usize, end_byte: usize, highlight: HighlightId) -> Self {
        Self {
            start_byte,
            end_byte,
            highlight,
        }
    }

    /// Releases this value wrapper.
    pub const fn destroy(self) {}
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

impl FoldRegion {
    /// Creates a foldable line range.
    pub const fn new(start_byte: usize, end_byte: usize, start_row: usize, end_row: usize) -> Self {
        Self {
            start_byte,
            end_byte,
            start_row,
            end_row,
        }
    }

    /// Releases this value wrapper.
    pub const fn destroy(self) {}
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

impl OutlineItem {
    /// Creates one outline entry.
    pub fn new(
        name: String,
        kind: String,
        start_byte: usize,
        end_byte: usize,
        start_row: usize,
        end_row: usize,
    ) -> Self {
        Self {
            name,
            kind,
            start_byte,
            end_byte,
            start_row,
            end_row,
        }
    }

    /// Releases the outline entry's owned strings.
    pub fn destroy(self) {
        let Self {
            mut name, mut kind, ..
        } = self;
        name.clear();
        kind.clear();
    }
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

impl SnapshotInner {
    /// Creates immutable snapshot inner state.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        version: u64,
        language_id: String,
        text_len: usize,
        has_errors: bool,
        runtime: Arc<LanguageRuntime>,
        resolver: Arc<dyn RuntimeResolver>,
        tree: Tree,
        highlights: HighlightSet,
        folds: Vec<FoldRegion>,
        outline: Vec<OutlineItem>,
    ) -> Self {
        Self {
            version,
            language_id,
            text_len,
            has_errors,
            runtime,
            resolver,
            tree,
            highlights,
            folds,
            outline,
        }
    }

    #[allow(dead_code)]
    /// Releases all snapshot-owned state explicitly.
    pub(crate) fn destroy(self) {
        let Self {
            language_id,
            runtime,
            resolver,
            tree,
            highlights,
            mut folds,
            mut outline,
            ..
        } = self;
        drop(language_id);
        drop(runtime);
        drop(resolver);
        drop(tree);
        drop(highlights);
        folds.clear();
        outline.clear();
    }
}

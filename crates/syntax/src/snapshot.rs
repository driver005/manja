use std::fmt;
use std::ops::Range;
use std::sync::Arc;

use tree_sitter::Tree;

use crate::SyntaxError;
use crate::highlight::HighlightBuilder;
use crate::runtime::{LanguageRuntime, RuntimeResolver};
use crate::text::{TextSnapshot, TextSnapshotExt};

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

/// Immutable set of highlight spans and their semantic name table.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HighlightSet {
    names: Vec<String>,
    spans: Vec<HighlightSpan>,
}

impl HighlightSet {
    pub(crate) fn from_raw(names: Vec<String>, mut spans: Vec<HighlightSpan>) -> Self {
        spans.sort_by(|left, right| {
            left.start_byte
                .cmp(&right.start_byte)
                .then_with(|| right.end_byte.cmp(&left.end_byte))
                .then_with(|| left.highlight.cmp(&right.highlight))
        });
        spans.dedup();
        Self { names, spans }
    }

    /// Resolves a semantic highlight identifier, for example `keyword` or
    /// `function.method`.
    pub fn name(&self, id: HighlightId) -> Option<&str> {
        self.names.get(id.0 as usize).map(String::as_str)
    }

    /// All semantic names referenced by this set's identifiers.
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// Highlight spans ordered by start byte, outer spans before inner spans.
    pub fn spans(&self) -> &[HighlightSpan] {
        &self.spans
    }

    /// Returns true when no spans were produced.
    pub fn is_empty(&self) -> bool {
        self.spans.is_empty()
    }

    /// Returns spans that intersect `range`, clipped to that range.
    pub fn spans_in_range(&self, range: Range<usize>) -> Vec<HighlightSpan> {
        self.spans
            .iter()
            .filter_map(|span| {
                let start = span.start_byte.max(range.start);
                let end = span.end_byte.min(range.end);
                (start < end).then_some(HighlightSpan {
                    start_byte: start,
                    end_byte: end,
                    highlight: span.highlight,
                })
            })
            .collect()
    }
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

/// Options controlling snapshot construction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotOptions {
    /// Byte range to highlight. `None` highlights the whole document.
    /// Large files should pass the visible range with [`SnapshotOptions::visible`].
    pub highlight_range: Option<Range<usize>>,
    /// Compute indentation-based folds.
    pub folds: bool,
    /// Compute outline entries from the tags query when available.
    pub outline: bool,
}

impl Default for SnapshotOptions {
    fn default() -> Self {
        Self::full()
    }
}

impl SnapshotOptions {
    /// Highlights the whole document and computes folds and outline.
    pub fn full() -> Self {
        Self {
            highlight_range: None,
            folds: true,
            outline: true,
        }
    }

    /// Highlights only `range` and skips whole-document folds and outline.
    pub fn visible(range: Range<usize>) -> Self {
        Self {
            highlight_range: Some(range),
            folds: false,
            outline: false,
        }
    }

    /// Sets the highlight byte range.
    pub fn with_highlight_range(mut self, range: Option<Range<usize>>) -> Self {
        self.highlight_range = range;
        self
    }

    /// Enables or disables indentation folds.
    pub fn with_folds(mut self, folds: bool) -> Self {
        self.folds = folds;
        self
    }

    /// Enables or disables outline extraction.
    pub fn with_outline(mut self, outline: bool) -> Self {
        self.outline = outline;
        self
    }
}

struct SnapshotInner {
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
}

/// Immutable, versioned syntax result safe to send between threads.
///
/// Cloning is cheap (`Arc`). A snapshot retains its parse tree and compiled
/// language runtime, never document text.
#[derive(Clone)]
pub struct SyntaxSnapshot {
    inner: Arc<SnapshotInner>,
}

impl fmt::Debug for SyntaxSnapshot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SyntaxSnapshot")
            .field("version", &self.inner.version)
            .field("language_id", &self.inner.language_id)
            .field("text_len", &self.inner.text_len)
            .field("has_errors", &self.inner.has_errors)
            .field("highlights", &self.inner.highlights.spans().len())
            .field("folds", &self.inner.folds.len())
            .field("outline", &self.inner.outline.len())
            .finish()
    }
}

impl SyntaxSnapshot {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        version: u64,
        language_id: String,
        text_len: usize,
        runtime: Arc<LanguageRuntime>,
        resolver: Arc<dyn RuntimeResolver>,
        tree: Tree,
        highlights: HighlightSet,
        folds: Vec<FoldRegion>,
        outline: Vec<OutlineItem>,
    ) -> Self {
        let has_errors = tree.root_node().has_error();
        Self {
            inner: Arc::new(SnapshotInner {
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
            }),
        }
    }

    /// Caller document version this snapshot was produced for.
    pub fn version(&self) -> u64 {
        self.inner.version
    }

    /// Canonical language identifier.
    pub fn language_id(&self) -> &str {
        &self.inner.language_id
    }

    /// Document length in bytes at snapshot time.
    pub fn text_len(&self) -> usize {
        self.inner.text_len
    }

    /// True when the parse tree contains error or missing nodes. Malformed
    /// text still yields a snapshot; callers can decide how to render it.
    pub fn has_errors(&self) -> bool {
        self.inner.has_errors
    }

    /// True when `version` matches this snapshot's version.
    pub fn matches_version(&self, version: u64) -> bool {
        self.inner.version == version
    }

    /// The parsed tree-sitter tree.
    pub fn tree(&self) -> &Tree {
        &self.inner.tree
    }

    /// Highlights computed when the snapshot was created.
    pub fn highlights(&self) -> &HighlightSet {
        &self.inner.highlights
    }

    /// Resolves a highlight identifier from [`SyntaxSnapshot::highlights`].
    pub fn highlight_name(&self, id: HighlightId) -> Option<&str> {
        self.inner.highlights.name(id)
    }

    /// Computes highlights for `range` from the stored tree without reparsing.
    ///
    /// `text` must be the snapshot's version of the document. This is the
    /// preferred query for large documents when only visible rows need colors.
    pub fn highlights_in(
        &self,
        text: &(impl TextSnapshot + ?Sized),
        range: Range<usize>,
    ) -> Result<HighlightSet, SyntaxError> {
        if text.len() != self.inner.text_len {
            return Err(SyntaxError::TextLengthMismatch {
                expected: self.inner.text_len,
                actual: text.len(),
            });
        }
        text.validate_range(&range)?;
        HighlightBuilder::collect(
            self.inner.runtime.as_ref(),
            &self.inner.tree,
            text,
            range,
            self.inner.resolver.as_ref(),
        )
    }

    /// Highlights a contiguous whole document from the stored tree.
    ///
    /// This path walks the compiled highlight and injection queries directly;
    /// it does not retain or copy the document text.
    pub fn highlight_contiguous(&self, text: &str) -> Result<HighlightSet, SyntaxError> {
        if text.len() != self.inner.text_len {
            return Err(SyntaxError::TextLengthMismatch {
                expected: self.inner.text_len,
                actual: text.len(),
            });
        }
        HighlightBuilder::collect(
            self.inner.runtime.as_ref(),
            &self.inner.tree,
            text,
            0..text.len(),
            self.inner.resolver.as_ref(),
        )
    }

    /// Indentation-based fold regions computed at snapshot time.
    pub fn folds(&self) -> &[FoldRegion] {
        &self.inner.folds
    }

    /// Outline entries computed from the tags query at snapshot time.
    pub fn outline(&self) -> &[OutlineItem] {
        &self.inner.outline
    }
}

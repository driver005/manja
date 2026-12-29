use super::*;

/// Immutable, versioned syntax result safe to send between threads.
///
/// Cloning is cheap (`Arc`). A snapshot retains its parse tree and compiled
/// language runtime, never document text.
#[derive(Clone)]
pub struct SyntaxSnapshot {
    pub(super) inner: Arc<SnapshotInner>,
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
            inner: Arc::new(SnapshotInner::new(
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
            )),
        }
    }

    /// Releases this handle to the immutable snapshot inner state.
    pub fn destroy(self) {
        let Self { inner } = self;
        drop(inner);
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

use crate::types::HighlightSpan;

/// Owned highlight result with names indexed by `highlight_id`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct HighlightBatch {
    pub(crate) spans: Vec<HighlightSpan>,
    pub(crate) names: Vec<String>,
}

impl HighlightBatch {
    /// Creates an empty highlight batch.
    #[must_use]
    #[allow(dead_code)]
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Returns the semantic name for a span when its index is valid.
    #[must_use]
    #[allow(dead_code)]
    pub(crate) fn name_for(&self, span: &HighlightSpan) -> Option<&str> {
        self.names
            .get(span.highlight_id as usize)
            .map(String::as_str)
    }

    /// Releases highlight span and name storage.
    #[allow(dead_code)]
    pub(crate) fn destroy(mut self) {
        self.spans.clear();
        self.names.clear();
    }
}

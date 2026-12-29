use super::*;

/// Owned highlight result with names indexed by `highlight_id`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HighlightBatch {
    pub spans: Vec<HighlightSpan>,
    pub names: Vec<String>,
}

impl HighlightBatch {
    /// Creates an empty highlight batch.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the semantic name for a span when its index is valid.
    #[must_use]
    pub fn name_for(&self, span: &HighlightSpan) -> Option<&str> {
        self.names
            .get(span.highlight_id as usize)
            .map(String::as_str)
    }

    /// Releases highlight span and name storage.
    pub fn destroy(mut self) {
        self.spans.clear();
        self.names.clear();
    }
}

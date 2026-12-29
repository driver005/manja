use super::*;

/// Immutable set of highlight spans and their semantic name table.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HighlightSet {
    pub(super) names: Vec<String>,
    pub(super) spans: Vec<HighlightSpan>,
}

impl HighlightSet {
    /// Creates a highlight set, sorting and deduplicating its spans.
    pub fn new(names: Vec<String>, mut spans: Vec<HighlightSpan>) -> Self {
        spans.sort_by(|left, right| {
            left.start_byte
                .cmp(&right.start_byte)
                .then_with(|| right.end_byte.cmp(&left.end_byte))
                .then_with(|| left.highlight.cmp(&right.highlight))
        });
        spans.dedup();
        Self { names, spans }
    }

    pub(crate) fn from_raw(names: Vec<String>, spans: Vec<HighlightSpan>) -> Self {
        Self::new(names, spans)
    }

    /// Releases the highlight set's name and span buffers.
    pub fn destroy(self) {
        let Self {
            mut names,
            mut spans,
        } = self;
        names.clear();
        spans.clear();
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

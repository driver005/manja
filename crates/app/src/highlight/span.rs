use std::collections::{BTreeSet, HashMap};

use crate::syntax::HighlightBatch;

use super::TokenClass;

/// A styled byte range within one display line's text.
///
/// `start` and `end` are UTF-8 byte offsets relative to the start of the line
/// content (line ending excluded). Providers should emit ranges on character
/// boundaries; [`TokenSpan::normalize`] clamps and snaps malformed input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TokenSpan {
    /// Inclusive start byte offset within the line.
    pub start: usize,
    /// Exclusive end byte offset within the line.
    pub end: usize,
    /// Semantic class for the range.
    pub class: TokenClass,
}

impl TokenSpan {
    /// Creates a token span from line-local byte offsets.
    pub const fn new(start: usize, end: usize, class: TokenClass) -> Self {
        Self { start, end, class }
    }

    /// Drops this value-only token span.
    #[allow(dead_code)]
    pub const fn destroy(self) {
        let _ = self;
    }

    /// Clamps, character-boundary-snaps, sorts, and de-overlaps token spans.
    ///
    /// The result is sorted by start offset and contains only non-empty spans,
    /// suitable for building shaped text runs. Overlapping spans are truncated
    /// at the earlier span's end.
    #[must_use]
    pub fn normalize(text: &str, spans: &[TokenSpan]) -> Vec<TokenSpan> {
        let mut cleaned = Vec::with_capacity(spans.len());
        for span in spans {
            let mut start = span.start.min(text.len());
            while start > 0 && !text.is_char_boundary(start) {
                start -= 1;
            }
            let mut end = span.end.min(text.len());
            while end > start && !text.is_char_boundary(end) {
                end -= 1;
            }
            if start < end {
                cleaned.push(TokenSpan {
                    start,
                    end,
                    class: span.class,
                });
            }
        }
        cleaned.sort_by_key(|span| (span.start, span.end));

        let mut normalized = Vec::with_capacity(cleaned.len());
        let mut cursor = 0usize;
        for span in cleaned {
            if span.end <= cursor {
                continue;
            }
            let start = span.start.max(cursor);
            if start < span.end {
                normalized.push(TokenSpan {
                    start,
                    end: span.end,
                    class: span.class,
                });
                cursor = span.end;
            }
        }
        normalized
    }

    /// Builds non-overlapping line-local spans from a runtime highlight batch.
    pub(super) fn line_spans(
        batch: &HighlightBatch,
        classes: &HashMap<u32, TokenClass>,
        content_start: usize,
        line_len: usize,
    ) -> Vec<TokenSpan> {
        if line_len == 0 {
            return Vec::new();
        }
        let line_end = content_start.saturating_add(line_len);
        let mut candidates = Vec::new();
        for span in &batch.spans {
            let (Ok(span_start), Ok(span_end)) = (
                usize::try_from(span.start_byte),
                usize::try_from(span.end_byte),
            ) else {
                continue;
            };
            let start = span_start.max(content_start);
            let end = span_end.min(line_end);
            if start >= end {
                continue;
            }
            let class = classes
                .get(&span.highlight_id)
                .copied()
                .unwrap_or(TokenClass::Other);
            candidates.push((start - content_start, end - content_start, class));
        }
        if candidates.is_empty() {
            return Vec::new();
        }

        let mut boundaries = BTreeSet::new();
        boundaries.insert(0);
        boundaries.insert(line_len);
        for &(start, end, _) in &candidates {
            boundaries.insert(start);
            boundaries.insert(end);
        }
        let boundaries: Vec<usize> = boundaries.into_iter().collect();

        let mut spans: Vec<TokenSpan> = Vec::new();
        for pair in boundaries.windows(2) {
            let start = pair[0];
            let end = pair[1];
            if start >= end {
                continue;
            }
            // Candidates preserve parse-query order. Later, more specific spans
            // (for example a function name inside a declaration) win per segment.
            let mut best: Option<TokenClass> = None;
            for &(candidate_start, candidate_end, class) in &candidates {
                if candidate_start <= start && end <= candidate_end {
                    best = Some(class);
                }
            }
            let Some(class) = best else {
                continue;
            };
            if let Some(last) = spans.last_mut()
                && last.end == start
                && last.class == class
            {
                last.end = end;
            } else {
                spans.push(TokenSpan::new(start, end, class));
            }
        }
        spans
    }
}

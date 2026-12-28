//! Syntax highlight handoff for the GPUI editor view.
//!
//! This module contains no syntax implementation. Future `manja-syntax` support
//! plugs in through [`HighlightProvider`], returning semantic [`TokenSpan`]s
//! per visible logical line. The app theme maps [`TokenClass`] values to colors
//! in `editor_view`; syntax spans never carry GPUI types.

use manja_editor::Version;

/// Semantic token category produced by a syntax provider.
///
/// Variants are part of the public highlight hook for future `manja-syntax`
/// integration even though the default provider emits none yet.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum TokenClass {
    /// Language keyword or storage modifier.
    Keyword,
    /// String or character literal.
    String,
    /// Comment.
    Comment,
    /// Numeric literal.
    Number,
    /// Function name or call.
    Function,
    /// Type or type constructor.
    Type,
    /// Variable or binding.
    Variable,
    /// Constant.
    Constant,
    /// Operator.
    Operator,
    /// Punctuation or delimiter.
    Punctuation,
    /// Attribute or annotation.
    Attribute,
    /// Tag name.
    Tag,
    /// Invalid or error text.
    Invalid,
    /// Any other captured class.
    Other,
}

/// A styled byte range within one display line's text.
///
/// `start` and `end` are UTF-8 byte offsets relative to the start of the line
/// content (line ending excluded). Providers should emit ranges on character
/// boundaries; [`normalize_spans`] clamps and snaps malformed input.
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
    #[allow(dead_code)]
    pub const fn new(start: usize, end: usize, class: TokenClass) -> Self {
        Self { start, end, class }
    }
}

/// Source of semantic highlight spans for visible lines.
///
/// Implementations receive the document version and line text so they can
/// discard stale data and avoid copying the whole document. The default
/// provider returns no spans.
pub trait HighlightProvider {
    /// Returns semantic spans for the visible line at `line` (zero-based).
    fn spans(&self, version: Version, line: usize, text: &str) -> Vec<TokenSpan>;
}

/// Default provider used until a syntax service is attached.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoHighlights;

impl HighlightProvider for NoHighlights {
    fn spans(&self, _version: Version, _line: usize, _text: &str) -> Vec<TokenSpan> {
        Vec::new()
    }
}

/// Clamps, character-boundary-snaps, sorts, and de-overlaps token spans.
///
/// The result is sorted by start offset and contains only non-empty spans,
/// suitable for building shaped text runs. Overlapping spans are truncated at
/// the earlier span's end.
pub fn normalize_spans(text: &str, spans: &[TokenSpan]) -> Vec<TokenSpan> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_provider_returns_no_spans() {
        let provider = NoHighlights;
        assert!(provider.spans(0, 0, "fn main() {}").is_empty());
    }

    #[test]
    fn normalize_clamps_snaps_sorts_and_deoverlaps() {
        let text = "éabc"; // 'é' is two bytes
        let spans = vec![
            TokenSpan::new(3, 99, TokenClass::Number),
            TokenSpan::new(0, 1, TokenClass::Keyword), // snaps end to 0, dropped
            TokenSpan::new(0, 3, TokenClass::String),  // covers 0..3
            TokenSpan::new(2, 5, TokenClass::Comment), // clipped to 3..5, wins over Number
            TokenSpan::new(3, 4, TokenClass::Variable), // fully overlapped, dropped
        ];
        assert_eq!(
            normalize_spans(text, &spans),
            vec![
                TokenSpan::new(0, 3, TokenClass::String),
                TokenSpan::new(3, 5, TokenClass::Comment),
            ]
        );
        assert!(normalize_spans("", &[TokenSpan::new(0, 5, TokenClass::Other)]).is_empty());
    }
}

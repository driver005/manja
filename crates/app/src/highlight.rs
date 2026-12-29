//! Plugin-runtime syntax highlighting for the GPUI editor view.
//!
//! [`SyntaxHighlighter`] owns a [`runtime::PluginRuntime`] with the static
//! built-in plugins registered and activated, plus an
//! [`AppDocumentProvider`] that serves immutable editor rope snapshots to the
//! syntax plugin through the runtime host callbacks. It turns the visible-range
//! runtime [`runtime::HighlightBatch`] into semantic [`TokenSpan`] values for
//! each rendered line. Theme colors stay in [`crate::editor_view`].
//!
//! Sessions are created with the runtime [`runtime::SyntaxService`]. When a
//! document version changes, the highlighter applies one incremental
//! [`runtime::SyntaxEdit`] only for a single safe edit delta reported by the
//! editor edit log and only when the old snapshot is still retained; every
//! other revision (multiple deltas, multi-version jump, missing history, or a
//! plugin error) reopens the session at the current version. Highlight work
//! remains synchronous on the UI thread for now and is requested only for the
//! visible byte range.

use std::collections::{BTreeSet, HashMap};
use std::ops::Range;
use std::sync::Arc;

use builtins::BuiltinPlugins;
use editor::{Editor, Version};
use runtime::{
    DocumentProvider as RuntimeDocumentProvider, HighlightBatch, PluginRuntime, RuntimeError,
    SyntaxEdit, SyntaxService, SyntaxSession,
};

use crate::document::AppDocumentProvider;

/// Semantic token category produced by the syntax provider.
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

impl TokenClass {
    /// Maps a runtime highlight capture name (for example `function.method`)
    /// to an app semantic token class.
    #[must_use]
    pub fn from_highlight_name(name: &str) -> Self {
        let base = name.split('.').next().unwrap_or(name);
        match base {
            "keyword" | "storage" | "conditional" | "repeat" | "include" | "exception"
            | "preproc" | "define" | "label" | "namespace" | "module" => Self::Keyword,
            "string" | "character" | "escape" => Self::String,
            "comment" => Self::Comment,
            "number" | "float" | "integer" => Self::Number,
            "function" | "method" => Self::Function,
            "type" | "class" | "struct" | "enum" | "interface" | "trait" | "constructor" => {
                Self::Type
            }
            "variable" | "parameter" | "property" | "field" => Self::Variable,
            "constant" | "boolean" => Self::Constant,
            "operator" => Self::Operator,
            "punctuation" | "delimiter" => Self::Punctuation,
            "attribute" | "annotation" | "decorator" => Self::Attribute,
            "tag" => Self::Tag,
            "error" | "invalid" => Self::Invalid,
            "text" | "markup" if name.contains("heading") || name.contains("title") => {
                Self::Keyword
            }
            _ => Self::Other,
        }
    }
}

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
    fn line_spans(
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

/// Source of semantic highlight spans for visible lines.
///
/// [`HighlightProvider::prepare`] runs once per frame before visible rows are
/// highlighted. [`HighlightProvider::spans`] then returns non-overlapping spans
/// relative to one line's text.
pub trait HighlightProvider {
    /// Prepares state for the frame and the byte range covered by visible rows.
    fn prepare(&mut self, _editor: &Editor, _visible_range: Range<usize>) {}

    /// Clears document-specific state while retaining owned host services.
    fn reset(&mut self) {}

    /// Returns semantic spans for one visible line.
    fn spans(
        &self,
        version: Version,
        line: usize,
        content_start: usize,
        text: &str,
    ) -> Vec<TokenSpan>;
}

#[cfg(test)]
mod tests;

pub use syntax_highlighter::SyntaxHighlighter;
mod syntax_highlighter;

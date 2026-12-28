//! Syntax highlight handoff for the GPUI editor view.
//!
//! [`SyntaxHighlighter`] owns a tree-sitter session (through `manja-syntax`) and
//! turns the visible-range syntax snapshot into semantic [`TokenSpan`] values
//! for each rendered line. Theme colors stay in [`crate::editor_view`].
//!
//! The UI thread currently reparses from scratch when the document version
//! changes. The editor layer does not yet expose the edit delta needed for
//! incremental `apply_byte_edit` calls; highlight queries themselves run only
//! for the visible line range.

use std::collections::{BTreeSet, HashMap};
use std::ops::Range;

use manja_editor::{Editor, Version};
use manja_languages::detect_language;
use manja_syntax::{HighlightSet, SnapshotOptions, SyntaxService, SyntaxSession, SyntaxSnapshot};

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
    pub const fn new(start: usize, end: usize, class: TokenClass) -> Self {
        Self { start, end, class }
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

    /// Returns semantic spans for one visible line.
    fn spans(
        &self,
        version: Version,
        line: usize,
        content_start: usize,
        text: &str,
    ) -> Vec<TokenSpan>;
}

/// Tree-sitter-backed highlight provider for the visible editor range.
#[derive(Debug, Default)]
pub struct SyntaxHighlighter {
    service: SyntaxService,
    language: Option<&'static str>,
    session: Option<SyntaxSession>,
    snapshot: Option<SyntaxSnapshot>,
    range: Option<Range<usize>>,
    classes: HashMap<u32, TokenClass>,
}

impl SyntaxHighlighter {
    /// Creates a highlighter with no document language selected yet.
    pub fn new() -> Self {
        Self::default()
    }

    fn reset(&mut self, language: Option<&'static str>) {
        self.language = language;
        self.session = None;
        self.snapshot = None;
        self.range = None;
        self.classes.clear();
    }
}

impl HighlightProvider for SyntaxHighlighter {
    fn prepare(&mut self, editor: &Editor, visible_range: Range<usize>) {
        let language = editor.path().and_then(detect_language).map(|def| def.id);
        if language != self.language {
            self.reset(language);
        }

        let Some(language) = self.language else {
            return;
        };

        let rope = editor.rope();
        let version = editor.version();
        let start = visible_range.start.min(rope.len());
        let end = visible_range.end.clamp(start, rope.len());
        let range = start..end;

        let version_matches = self
            .session
            .as_ref()
            .is_some_and(|session| session.version() == version);
        if !version_matches {
            self.session = self.service.open(language, version, rope).ok();
            self.snapshot = None;
            self.range = None;
            self.classes.clear();
        }

        let Some(session) = self.session.as_ref() else {
            return;
        };
        if self.snapshot.is_some() && self.range.as_ref() == Some(&range) {
            return;
        }

        match session.snapshot(rope, SnapshotOptions::visible(range.clone())) {
            Ok(snapshot) => {
                self.classes = snapshot_class_map(&snapshot);
                self.snapshot = Some(snapshot);
                self.range = Some(range);
            }
            Err(_) => {
                self.snapshot = None;
                self.range = None;
                self.classes.clear();
            }
        }
    }

    fn spans(
        &self,
        version: Version,
        _line: usize,
        content_start: usize,
        text: &str,
    ) -> Vec<TokenSpan> {
        let Some(snapshot) = self.snapshot.as_ref() else {
            return Vec::new();
        };
        if snapshot.version() != version {
            return Vec::new();
        }
        line_spans(
            snapshot.highlights(),
            &self.classes,
            content_start,
            text.len(),
        )
    }
}

fn snapshot_class_map(snapshot: &SyntaxSnapshot) -> HashMap<u32, TokenClass> {
    snapshot
        .highlights()
        .names()
        .iter()
        .enumerate()
        .map(|(index, name)| (index as u32, classify_highlight(name)))
        .collect()
}

fn classify_highlight(name: &str) -> TokenClass {
    let base = name.split('.').next().unwrap_or(name);
    match base {
        "keyword" | "storage" | "conditional" | "repeat" | "include" | "exception" | "preproc"
        | "define" | "label" | "namespace" | "module" => TokenClass::Keyword,
        "string" | "character" | "escape" => TokenClass::String,
        "comment" => TokenClass::Comment,
        "number" | "float" | "integer" => TokenClass::Number,
        "function" | "method" => TokenClass::Function,
        "type" | "class" | "struct" | "enum" | "interface" | "trait" | "constructor" => {
            TokenClass::Type
        }
        "variable" | "parameter" | "property" | "field" => TokenClass::Variable,
        "constant" | "boolean" => TokenClass::Constant,
        "operator" => TokenClass::Operator,
        "punctuation" | "delimiter" => TokenClass::Punctuation,
        "attribute" | "annotation" | "decorator" => TokenClass::Attribute,
        "tag" => TokenClass::Tag,
        "error" | "invalid" => TokenClass::Invalid,
        "text" | "markup" if name.contains("heading") || name.contains("title") => {
            TokenClass::Keyword
        }
        _ => TokenClass::Other,
    }
}

fn line_spans(
    highlights: &HighlightSet,
    classes: &HashMap<u32, TokenClass>,
    content_start: usize,
    line_len: usize,
) -> Vec<TokenSpan> {
    if line_len == 0 {
        return Vec::new();
    }
    let line_end = content_start.saturating_add(line_len);
    let mut candidates = Vec::new();
    for span in highlights.spans() {
        let start = span.start_byte.max(content_start);
        let end = span.end_byte.min(line_end);
        if start >= end {
            continue;
        }
        let class = classes
            .get(&span.highlight.0)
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

    #[test]
    fn highlight_names_map_to_semantic_classes() {
        assert_eq!(classify_highlight("keyword"), TokenClass::Keyword);
        assert_eq!(classify_highlight("function.method"), TokenClass::Function);
        assert_eq!(classify_highlight("string.special.key"), TokenClass::String);
        assert_eq!(classify_highlight("constant.builtin"), TokenClass::Constant);
        assert_eq!(classify_highlight("text.title"), TokenClass::Keyword);
        assert_eq!(
            classify_highlight("punctuation.bracket"),
            TokenClass::Punctuation
        );
        assert_eq!(classify_highlight("unknown-name"), TokenClass::Other);
    }

    #[test]
    fn syntax_highlighter_colors_visible_rust_line() {
        use std::time::{SystemTime, UNIX_EPOCH};

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "manja-highlight-test-{}-{nanos}.rs",
            std::process::id()
        ));
        std::fs::write(&path, "fn main() { let value = 42; }\n").expect("write fixture");
        let editor = Editor::open_file(&path).expect("open fixture");
        let _ = std::fs::remove_file(&path);

        let mut highlighter = SyntaxHighlighter::new();
        let len = editor.rope().len();
        highlighter.prepare(&editor, 0..len);
        let line = editor.line(0).expect("first line");
        let spans = highlighter.spans(editor.version(), 0, 0, &line.text);
        assert!(!spans.is_empty());
        assert!(spans.iter().any(|span| span.class == TokenClass::Keyword));
        assert!(
            highlighter
                .spans(editor.version() + 1, 0, 0, &line.text)
                .is_empty()
        );
    }
}

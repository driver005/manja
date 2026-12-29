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

/// Plugin-runtime-backed highlight provider for the visible editor range.
pub struct SyntaxHighlighter {
    runtime: PluginRuntime,
    provider: Arc<AppDocumentProvider>,
    service: Option<SyntaxService>,
    document: Option<u64>,
    language: Option<String>,
    session: Option<SyntaxSession>,
    session_version: Option<u64>,
    batch: Option<HighlightBatch>,
    range: Option<Range<usize>>,
    classes: HashMap<u32, TokenClass>,
    last_error: Option<String>,
}

impl Default for SyntaxHighlighter {
    fn default() -> Self {
        Self::new()
    }
}

impl SyntaxHighlighter {
    /// Creates a highlighter with the built-in plugins registered, activated,
    /// and connected to an app document provider.
    ///
    /// Registration, activation, or missing-service failures degrade to plain
    /// text rendering and are recorded in [`Self::error`]; they never panic.
    #[must_use]
    pub fn new() -> Self {
        let provider = Arc::new(AppDocumentProvider::new());
        let mut runtime = PluginRuntime::new();
        let provider_handle: Arc<dyn RuntimeDocumentProvider> = provider.clone();
        runtime.register_document_provider(provider_handle);

        let mut last_error = None;
        let service = match Self::install_builtin_plugins(&mut runtime) {
            Ok(()) => match runtime.syntax_service() {
                Some(service) => Some(service),
                None => {
                    last_error = Some(String::from("syntax service is not registered"));
                    None
                }
            },
            Err(error) => {
                last_error = Some(error.to_string());
                let _ = runtime.shutdown();
                None
            }
        };
        Self::from_runtime(runtime, provider, service, last_error)
    }

    fn install_builtin_plugins(runtime: &mut PluginRuntime) -> Result<(), RuntimeError> {
        for descriptor in BuiltinPlugins::descriptors() {
            runtime.register_builtin(*descriptor)?;
        }
        runtime.activate_all()
    }

    fn from_runtime(
        runtime: PluginRuntime,
        provider: Arc<AppDocumentProvider>,
        service: Option<SyntaxService>,
        last_error: Option<String>,
    ) -> Self {
        Self {
            runtime,
            provider,
            service,
            document: None,
            language: None,
            session: None,
            session_version: None,
            batch: None,
            range: None,
            classes: HashMap::new(),
            last_error,
        }
    }

    /// Whether a live syntax service was obtained from the runtime.
    #[must_use]
    pub fn has_syntax_service(&self) -> bool {
        self.service.is_some()
    }

    /// Returns the last deterministic plugin/service error, when present.
    #[must_use]
    pub fn error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    /// Returns the app-owned snapshot provider registered with the runtime.
    #[must_use]
    pub fn document_provider(&self) -> &Arc<AppDocumentProvider> {
        &self.provider
    }

    /// Publishes the editor's current immutable rope snapshot.
    pub fn publish_current_snapshot(&self, editor: &Editor) {
        self.provider.publish_editor(editor);
    }

    fn clear_highlight(&mut self) {
        self.batch = None;
        self.range = None;
        self.classes.clear();
    }

    fn clear_document_state(&mut self) {
        self.session = None;
        self.session_version = None;
        self.language = None;
        self.clear_highlight();
    }

    fn open_session(
        &mut self,
        service: &SyntaxService,
        language: &str,
        document: u64,
        version: u64,
    ) -> bool {
        match service.create_session(language, document, version) {
            Ok(session) => {
                self.session = Some(session);
                self.session_version = Some(version);
                self.clear_highlight();
                self.last_error = None;
                true
            }
            Err(error) => {
                self.last_error = Some(error.to_string());
                self.session = None;
                self.session_version = None;
                self.clear_highlight();
                false
            }
        }
    }

    fn try_apply_incremental(&mut self, editor: &Editor, document: u64, version: u64) -> bool {
        let Some(session_version) = self.session_version else {
            return false;
        };
        if !self.provider.contains(document, session_version) {
            return false;
        }
        let Ok(deltas) = editor.edits_since(session_version) else {
            return false;
        };
        if deltas.len() != 1 {
            return false;
        }
        let delta = &deltas[0];
        if delta.version != version {
            return false;
        }
        let (Ok(start_byte), Ok(old_end_byte), Ok(new_end_byte)) = (
            u64::try_from(delta.start_byte),
            u64::try_from(delta.old_end_byte),
            u64::try_from(delta.new_end_byte),
        ) else {
            return false;
        };
        let edit = SyntaxEdit::new(delta.version, start_byte, old_end_byte, new_end_byte);
        let Some(session) = self.session.as_mut() else {
            return false;
        };
        match session.apply_edit(edit) {
            Ok(()) => {
                self.session_version = Some(version);
                self.clear_highlight();
                true
            }
            Err(error) => {
                self.last_error = Some(error.to_string());
                false
            }
        }
    }

    fn class_map(batch: &HighlightBatch) -> HashMap<u32, TokenClass> {
        batch
            .names
            .iter()
            .enumerate()
            .map(|(index, name)| (index as u32, TokenClass::from_highlight_name(name)))
            .collect()
    }
}

impl HighlightProvider for SyntaxHighlighter {
    fn reset(&mut self) {
        if let Some(document) = self.document.take() {
            self.document_provider().remove_document(document);
        }
        self.clear_document_state();
    }

    fn prepare(&mut self, editor: &Editor, visible_range: Range<usize>) {
        let document = editor.id().get();
        let version = editor.version();
        self.publish_current_snapshot(editor);

        if self.document != Some(document) {
            if let Some(previous) = self.document {
                self.provider.remove_document(previous);
            }
            self.document = Some(document);
            self.clear_document_state();
        }

        let Some(service) = self.service.clone() else {
            if self.last_error.is_none() {
                self.last_error = Some(String::from("syntax service is not available"));
            }
            self.session = None;
            self.session_version = None;
            self.clear_highlight();
            return;
        };
        if !service.is_available() {
            self.last_error = Some(String::from("syntax service is no longer active"));
            self.session = None;
            self.session_version = None;
            self.clear_highlight();
            return;
        }

        let language = editor
            .path()
            .and_then(|path| self.runtime.find_language_by_path(path))
            .map(|info| info.id);
        if language != self.language {
            self.session = None;
            self.session_version = None;
            self.language = language;
            self.clear_highlight();
        }

        let Some(language) = self.language.clone() else {
            self.session = None;
            self.session_version = None;
            self.clear_highlight();
            return;
        };

        let rope_len = editor.rope().len();
        let start = visible_range.start.min(rope_len);
        let end = visible_range.end.clamp(start, rope_len);
        let range = start..end;

        let needs_open = self.session.is_none();
        if needs_open {
            if !self.open_session(&service, &language, document, version) {
                return;
            }
        } else if self.session_version != Some(version)
            && !self.try_apply_incremental(editor, document, version)
        {
            self.session = None;
            self.session_version = None;
            if !self.open_session(&service, &language, document, version) {
                return;
            }
        }

        if self.range.as_ref() == Some(&range) && self.batch.is_some() {
            return;
        }

        let (Ok(start_u64), Ok(end_u64)) = (u64::try_from(start), u64::try_from(end)) else {
            self.clear_highlight();
            return;
        };
        let result = match self.session.as_mut() {
            Some(session) => session.highlight(version, start_u64..end_u64),
            None => {
                self.clear_highlight();
                return;
            }
        };
        match result {
            Ok(batch) => {
                self.classes = Self::class_map(&batch);
                self.batch = Some(batch);
                self.range = Some(range);
                self.last_error = None;
            }
            Err(error) => {
                self.last_error = Some(error.to_string());
                self.clear_highlight();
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
        let Some(batch) = self.batch.as_ref() else {
            return Vec::new();
        };
        if self.session_version != Some(version) {
            return Vec::new();
        }
        TokenSpan::line_spans(batch, &self.classes, content_start, text.len())
    }
}

impl Drop for SyntaxHighlighter {
    fn drop(&mut self) {
        self.session = None;
        let _ = self.runtime.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Mutex, PoisonError};
    use std::time::{SystemTime, UNIX_EPOCH};

    use editor::Mode;
    use runtime::PluginRuntime;

    use super::*;

    static RUNTIME_LOCK: Mutex<()> = Mutex::new(());

    struct TempFile {
        path: std::path::PathBuf,
    }

    impl TempFile {
        fn new(extension: &str, text: &str) -> Self {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock after epoch")
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "manja-highlight-test-{}-{}.{}",
                std::process::id(),
                nanos,
                extension
            ));
            std::fs::write(&path, text).expect("write fixture");
            Self { path }
        }

        fn editor(&self) -> Editor {
            Editor::open_file(&self.path).expect("open fixture")
        }
    }

    impl Drop for TempFile {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.path);
        }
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
            TokenSpan::normalize(text, &spans),
            vec![
                TokenSpan::new(0, 3, TokenClass::String),
                TokenSpan::new(3, 5, TokenClass::Comment),
            ]
        );
        assert!(TokenSpan::normalize("", &[TokenSpan::new(0, 5, TokenClass::Other)]).is_empty());
    }

    #[test]
    fn highlight_names_map_to_semantic_classes() {
        assert_eq!(
            TokenClass::from_highlight_name("keyword"),
            TokenClass::Keyword
        );
        assert_eq!(
            TokenClass::from_highlight_name("function.method"),
            TokenClass::Function
        );
        assert_eq!(
            TokenClass::from_highlight_name("string.special.key"),
            TokenClass::String
        );
        assert_eq!(
            TokenClass::from_highlight_name("constant.builtin"),
            TokenClass::Constant
        );
        assert_eq!(
            TokenClass::from_highlight_name("text.title"),
            TokenClass::Keyword
        );
        assert_eq!(
            TokenClass::from_highlight_name("punctuation.bracket"),
            TokenClass::Punctuation
        );
        assert_eq!(
            TokenClass::from_highlight_name("unknown-name"),
            TokenClass::Other
        );
    }

    #[test]
    fn syntax_highlighter_colors_visible_rust_line() {
        let _guard = RUNTIME_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
        let file = TempFile::new("rs", "fn main() { let value = 42; }\n");
        let editor = file.editor();

        let mut highlighter = SyntaxHighlighter::new();
        assert!(
            highlighter.has_syntax_service(),
            "{:?}",
            highlighter.error()
        );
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

    #[test]
    fn unknown_extension_renders_plain_text() {
        let _guard = RUNTIME_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
        let file = TempFile::new("unknownmanja", "fn main() { let value = 42; }\n");
        let editor = file.editor();
        let mut highlighter = SyntaxHighlighter::new();
        highlighter.prepare(&editor, 0..editor.rope().len());
        let line = editor.line(0).expect("first line");
        assert!(
            highlighter
                .spans(editor.version(), 0, 0, &line.text)
                .is_empty()
        );
        assert!(highlighter.session.is_none());
        assert!(highlighter.error().is_none());

        let untitled = Editor::new("fn main() {}\n");
        highlighter.prepare(&untitled, 0..untitled.rope().len());
        let line = untitled.line(0).expect("line");
        assert!(
            highlighter
                .spans(untitled.version(), 0, 0, &line.text)
                .is_empty()
        );
    }

    #[test]
    fn language_and_document_switch_reopens_sessions_and_evicts_old_documents() {
        let _guard = RUNTIME_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
        let rust_file = TempFile::new("rs", "fn main() { let value = 42; }\n");
        let json_file = TempFile::new("json", "{\"value\": 42}\n");
        let rust_editor = rust_file.editor();
        let json_editor = json_file.editor();

        let mut highlighter = SyntaxHighlighter::new();
        highlighter.prepare(&rust_editor, 0..rust_editor.rope().len());
        assert!(highlighter.language.as_deref() == Some("rust"));
        assert_eq!(highlighter.document, Some(rust_editor.id().get()));

        highlighter.prepare(&json_editor, 0..json_editor.rope().len());
        assert!(highlighter.language.as_deref() == Some("json"));
        assert_eq!(highlighter.document, Some(json_editor.id().get()));
        assert!(
            !highlighter
                .document_provider()
                .contains(rust_editor.id().get(), rust_editor.version())
        );
        let json_line = json_editor.line(0).expect("json line");
        assert!(
            !highlighter
                .spans(json_editor.version(), 0, 0, &json_line.text)
                .is_empty()
        );

        let second_rust = TempFile::new("rs", "fn other() -> i32 { 7 }\n");
        let second_editor = second_rust.editor();
        highlighter.prepare(&second_editor, 0..second_editor.rope().len());
        assert!(highlighter.language.as_deref() == Some("rust"));
        assert_eq!(highlighter.document, Some(second_editor.id().get()));
        let line = second_editor.line(0).expect("line");
        let spans = highlighter.spans(second_editor.version(), 0, 0, &line.text);
        assert!(spans.iter().any(|span| span.class == TokenClass::Keyword));
    }

    #[test]
    fn snapshot_publish_evicts_old_versions_and_incremental_edit_stays_correct() {
        let _guard = RUNTIME_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
        let file = TempFile::new("rs", "");
        let mut editor = file.editor();
        editor.set_mode(Mode::Insert);
        let mut highlighter = SyntaxHighlighter::new();
        let document = editor.id().get();

        highlighter.prepare(&editor, 0..editor.rope().len());
        for index in 1..=9_u64 {
            editor.insert_text("fn f() {}\n");
            highlighter.prepare(&editor, 0..editor.rope().len());
            assert_eq!(editor.version(), index);
            assert!(highlighter.document_provider().contains(document, index));
        }
        let versions = highlighter.document_provider().versions(document);
        assert_eq!(
            versions.len(),
            crate::document::DEFAULT_MAX_VERSIONS_PER_DOCUMENT
        );
        assert_eq!(versions.first().copied(), Some(2));
        assert_eq!(
            highlighter.document_provider().snapshot_len(document, 0),
            Err(runtime::DocumentError::VersionNotFound)
        );

        let line = editor.line(0).expect("line");
        let spans = highlighter.spans(editor.version(), 0, 0, &line.text);
        assert!(spans.iter().any(|span| span.class == TokenClass::Keyword));
    }

    #[test]
    fn missing_syntax_service_falls_back_to_plain_text() {
        let _guard = RUNTIME_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
        let file = TempFile::new("rs", "fn main() {}\n");
        let editor = file.editor();
        let provider = Arc::new(AppDocumentProvider::new());
        let mut runtime = PluginRuntime::new();
        let provider_handle: Arc<dyn RuntimeDocumentProvider> = provider.clone();
        runtime.register_document_provider(provider_handle);
        let mut highlighter =
            SyntaxHighlighter::from_runtime(runtime, provider, None, Some("no service".to_owned()));
        assert!(!highlighter.has_syntax_service());
        highlighter.prepare(&editor, 0..editor.rope().len());
        let line = editor.line(0).expect("line");
        assert!(
            highlighter
                .spans(editor.version(), 0, 0, &line.text)
                .is_empty()
        );
        assert_eq!(highlighter.error(), Some("no service"));
    }

    #[test]
    fn shut_down_runtime_clears_spans_without_panicking() {
        let _guard = RUNTIME_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
        let file = TempFile::new("rs", "fn main() { let value = 42; }\n");
        let editor = file.editor();
        let mut highlighter = SyntaxHighlighter::new();
        highlighter.prepare(&editor, 0..editor.rope().len());
        let line = editor.line(0).expect("line");
        assert!(
            !highlighter
                .spans(editor.version(), 0, 0, &line.text)
                .is_empty()
        );

        highlighter.runtime.shutdown().expect("shutdown runtime");
        highlighter.prepare(&editor, 0..editor.rope().len());
        assert!(
            highlighter
                .spans(editor.version(), 0, 0, &line.text)
                .is_empty()
        );
        assert!(highlighter.error().is_some());
    }

    #[test]
    fn reset_releases_document_snapshots_but_keeps_runtime_alive() {
        let _guard = RUNTIME_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
        let first_file = TempFile::new("rs", "fn first() {}\n");
        let second_file = TempFile::new("rs", "fn second() {}\n");
        let first = first_file.editor();
        let second = second_file.editor();
        let mut highlighter = SyntaxHighlighter::new();
        highlighter.prepare(&first, 0..first.rope().len());
        let first_id = first.id().get();
        assert!(highlighter.document_provider().contains(first_id, 0));

        highlighter.reset();
        assert!(!highlighter.document_provider().contains(first_id, 0));
        assert!(highlighter.has_syntax_service());
        highlighter.prepare(&second, 0..second.rope().len());
        let line = second.line(0).expect("line");
        assert!(
            highlighter
                .spans(second.version(), 0, 0, &line.text)
                .iter()
                .any(|span| span.class == TokenClass::Keyword)
        );
    }
}

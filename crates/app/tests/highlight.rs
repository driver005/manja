use std::sync::{Arc, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use editor::{Editor, Mode};
use runtime::PluginRuntime;

use crate::document::AppDocumentProvider;
use crate::documentplugin::DocumentPlugin;
use crate::error::DocumentSnapshotError;

use super::*;
use crate::fixture::PluginFixture;

static RUNTIME_LOCK: Mutex<()> = Mutex::new(());

fn runtime_with_document_plugin(provider: &Arc<AppDocumentProvider>) -> PluginRuntime {
    let mut runtime = PluginRuntime::new();
    runtime
        .register_host_plugin(
            DocumentPlugin::manifest(),
            Arc::new(DocumentPlugin::new(Arc::clone(provider))),
        )
        .expect("register document plugin");
    runtime
}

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
    let plugin = PluginFixture::new();

    let mut highlighter = SyntaxHighlighter::new(plugin.path());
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
    let plugin = PluginFixture::new();
    let mut highlighter = SyntaxHighlighter::new(plugin.path());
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
    let plugin = PluginFixture::new();

    let mut highlighter = SyntaxHighlighter::new(plugin.path());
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
    let plugin = PluginFixture::new();
    let mut highlighter = SyntaxHighlighter::new(plugin.path());
    let document = editor.id().get();

    highlighter.prepare(&editor, 0..editor.rope().len());
    for index in 1..=9_u64 {
        editor.insert_text("fn f() {}\n");
        highlighter.prepare(&editor, 0..editor.rope().len());
        assert_eq!(editor.version(), index);
        assert!(highlighter.document_provider().contains(document, index));
    }
    let kept_versions: Vec<u64> = (0..=9)
        .filter(|version| highlighter.document_provider().contains(document, *version))
        .collect();
    assert_eq!(
        kept_versions.len(),
        crate::consts::DEFAULT_MAX_VERSIONS_PER_DOCUMENT
    );
    assert_eq!(kept_versions.first().copied(), Some(2));
    assert_eq!(
        highlighter.document_provider().snapshot_len(document, 0),
        Err(DocumentSnapshotError::VersionNotFound)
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
    let runtime = runtime_with_document_plugin(&provider);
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
fn missing_plugin_directory_falls_back_to_plain_text() {
    let _guard = RUNTIME_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let file = TempFile::new("rs", "fn main() {}\n");
    let editor = file.editor();
    let missing = file.path.with_extension("missing-plugins");
    let mut highlighter = SyntaxHighlighter::new(&missing);
    assert!(!highlighter.has_syntax_service());
    assert!(highlighter.error().is_some());
    highlighter.prepare(&editor, 0..editor.rope().len());
    let line = editor.line(0).expect("line");
    assert!(
        highlighter
            .spans(editor.version(), 0, 0, &line.text)
            .is_empty()
    );
    assert!(highlighter.error().is_some());
}

#[test]
fn shut_down_runtime_clears_spans_without_panicking() {
    let _guard = RUNTIME_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let file = TempFile::new("rs", "fn main() { let value = 42; }\n");
    let editor = file.editor();
    let plugin = PluginFixture::new();
    let mut highlighter = SyntaxHighlighter::new(plugin.path());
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
    let plugin = PluginFixture::new();
    let mut highlighter = SyntaxHighlighter::new(plugin.path());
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

#[test]
fn semantic_class_mapping_covers_all_name_prefixes() {
    let cases = [
        ("keyword", TokenClass::Keyword),
        ("storage.type", TokenClass::Keyword),
        ("conditional", TokenClass::Keyword),
        ("repeat", TokenClass::Keyword),
        ("include", TokenClass::Keyword),
        ("exception", TokenClass::Keyword),
        ("preproc", TokenClass::Keyword),
        ("define", TokenClass::Keyword),
        ("label", TokenClass::Keyword),
        ("namespace", TokenClass::Keyword),
        ("module", TokenClass::Keyword),
        ("string", TokenClass::String),
        ("character", TokenClass::String),
        ("escape", TokenClass::String),
        ("comment.line", TokenClass::Comment),
        ("number", TokenClass::Number),
        ("float", TokenClass::Number),
        ("integer", TokenClass::Number),
        ("function", TokenClass::Function),
        ("method", TokenClass::Function),
        ("type", TokenClass::Type),
        ("class", TokenClass::Type),
        ("struct", TokenClass::Type),
        ("enum", TokenClass::Type),
        ("interface", TokenClass::Type),
        ("trait", TokenClass::Type),
        ("constructor", TokenClass::Type),
        ("variable", TokenClass::Variable),
        ("parameter", TokenClass::Variable),
        ("property", TokenClass::Variable),
        ("field", TokenClass::Variable),
        ("constant", TokenClass::Constant),
        ("boolean", TokenClass::Constant),
        ("operator", TokenClass::Operator),
        ("punctuation", TokenClass::Punctuation),
        ("delimiter", TokenClass::Punctuation),
        ("attribute", TokenClass::Attribute),
        ("annotation", TokenClass::Attribute),
        ("decorator", TokenClass::Attribute),
        ("tag", TokenClass::Tag),
        ("error", TokenClass::Invalid),
        ("invalid", TokenClass::Invalid),
        ("text.title", TokenClass::Keyword),
        ("markup.heading", TokenClass::Keyword),
        ("text.plain", TokenClass::Other),
        ("markup", TokenClass::Other),
        ("unknown", TokenClass::Other),
    ];
    for (name, expected) in cases {
        assert_eq!(TokenClass::from_highlight_name(name), expected, "{name}");
    }
}

#[test]
fn token_span_normalize_handles_edge_cases() {
    let text = "éabc";
    assert_eq!(
        TokenSpan::normalize(
            text,
            &[
                TokenSpan::new(1, 4, TokenClass::Number),
                TokenSpan::new(4, 4, TokenClass::Keyword),
                TokenSpan::new(99, 100, TokenClass::String),
                TokenSpan::new(2, 2, TokenClass::Comment),
            ],
        ),
        vec![TokenSpan::new(0, 4, TokenClass::Number)]
    );
    assert_eq!(
        TokenSpan::normalize(
            text,
            &[
                TokenSpan::new(0, 2, TokenClass::Keyword),
                TokenSpan::new(0, 4, TokenClass::Variable),
            ],
        ),
        vec![
            TokenSpan::new(0, 2, TokenClass::Keyword),
            TokenSpan::new(2, 4, TokenClass::Variable),
        ]
    );
}

#[test]
fn default_highlight_provider_methods_are_noops() {
    struct PlainProvider;
    impl HighlightProvider for PlainProvider {
        fn spans(
            &self,
            _version: editor::Version,
            _line: usize,
            _content_start: usize,
            _text: &str,
        ) -> Vec<TokenSpan> {
            Vec::new()
        }
    }
    let mut provider = PlainProvider;
    let editor = Editor::new("plain");
    HighlightProvider::prepare(&mut provider, &editor, 0..5);
    HighlightProvider::reset(&mut provider);
    assert!(provider.spans(0, 0, 0, "plain").is_empty());
}

#[test]
fn class_map_indexes_names_in_order() {
    let batch = crate::syntax::HighlightBatch {
        spans: Vec::new(),
        names: vec![
            String::from("keyword"),
            String::from("function.method"),
            String::from("unexpected"),
        ],
    };
    let map = SyntaxHighlighter::class_map(&batch);
    assert_eq!(map.get(&0), Some(&TokenClass::Keyword));
    assert_eq!(map.get(&1), Some(&TokenClass::Function));
    assert_eq!(map.get(&2), Some(&TokenClass::Other));
    assert_eq!(map.get(&3), None);
}

#[test]
fn missing_service_without_prior_error_reports_unavailable_and_resets_cleanly() {
    let provider = Arc::new(AppDocumentProvider::new());
    let runtime = runtime_with_document_plugin(&provider);
    let mut highlighter = SyntaxHighlighter::from_runtime(runtime, provider, None, None);
    let editor = Editor::new("plain text\n");
    highlighter.prepare(&editor, 0..editor.rope().len());
    assert_eq!(highlighter.error(), Some("syntax service is not available"));
    let line = editor.line(0).expect("line");
    assert!(
        highlighter
            .spans(editor.version(), 0, 0, &line.text)
            .is_empty()
    );
    highlighter.reset();
    assert!(
        !highlighter
            .document_provider()
            .contains(editor.id().get(), 0)
    );
}

#[test]
fn highlighter_reopens_on_multi_delta_missing_snapshot_and_history_loss() {
    let _guard = RUNTIME_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let file = TempFile::new("rs", "fn one() {}\nfn two() {}\nfn three() {}\n");
    let mut editor = file.editor();
    let plugin = PluginFixture::new();
    let mut highlighter = SyntaxHighlighter::new(plugin.path());
    let document = editor.id().get();

    assert!(!highlighter.try_apply_incremental(&editor, document, editor.version()));
    highlighter.prepare(&editor, 0..editor.rope().len());
    assert_eq!(highlighter.session_version, Some(0));

    editor.set_mode(Mode::Insert);
    editor.select_all();
    editor.execute(editor::Command::Indent);
    assert!(editor.edits_since(0).unwrap().len() > 1);
    highlighter.prepare(&editor, 0..editor.rope().len());
    assert_eq!(highlighter.session_version, Some(editor.version()));
    let line = editor.line(0).expect("line");
    assert!(
        !highlighter
            .spans(editor.version(), 0, 0, &line.text)
            .is_empty()
    );

    editor.insert_text("x");
    highlighter.document_provider().remove_document(document);
    highlighter.prepare(&editor, 0..editor.rope().len());
    assert_eq!(highlighter.session_version, Some(editor.version()));
    let line = editor.line(0).expect("line");
    assert!(
        !highlighter
            .spans(editor.version(), 0, 0, &line.text)
            .is_empty()
    );

    editor.break_undo_group();
    editor.insert_text("y");
    editor.clear_edit_history();
    highlighter.prepare(&editor, 0..editor.rope().len());
    assert_eq!(highlighter.session_version, Some(editor.version()));
    let line = editor.line(0).expect("line");
    assert!(
        !highlighter
            .spans(editor.version(), 0, 0, &line.text)
            .is_empty()
    );

    let service = highlighter.service.clone().expect("syntax service");
    let mut descriptor = abi::ManjaLanguageDescriptorV1::empty();
    descriptor.id = abi::ManjaString::from_text("python");
    descriptor.display_name = abi::ManjaString::from_text("Python");
    let pointer = std::ptr::from_ref(&descriptor);
    let resolution =
        crate::types::LanguageResolution::new("python".to_owned(), pointer, vec![pointer]);
    assert!(!highlighter.open_session(&service, &resolution, document, editor.version()));
    assert!(highlighter.session.is_none());
    assert!(highlighter.error().is_some());
}

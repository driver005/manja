use std::sync::Arc;
use std::sync::atomic::{AtomicI32, Ordering};

use abi::ManjaStatus;
use runtime::{
    DocumentError, DocumentProvider, HighlightBatch, HighlightSpan, InMemoryDocumentProvider,
    PluginRuntime, RuntimeError, SyntaxEdit,
};

use support::TestWorkspace;

mod support;

struct CountingProvider {
    inner: InMemoryDocumentProvider,
    length_calls: AtomicI32,
    read_calls: AtomicI32,
}

impl CountingProvider {
    fn new() -> Self {
        Self {
            inner: InMemoryDocumentProvider::new(),
            length_calls: AtomicI32::new(0),
            read_calls: AtomicI32::new(0),
        }
    }
}

impl DocumentProvider for CountingProvider {
    fn length(&self, document: u64, version: u64) -> Result<u64, DocumentError> {
        self.length_calls.fetch_add(1, Ordering::SeqCst);
        self.inner.length(document, version)
    }

    fn read(
        &self,
        document: u64,
        version: u64,
        offset: u64,
        buffer: &mut [u8],
    ) -> Result<usize, DocumentError> {
        self.read_calls.fetch_add(1, Ordering::SeqCst);
        self.inner.read(document, version, offset, buffer)
    }
}

struct ErrorProvider {
    inner: InMemoryDocumentProvider,
    length_error: Option<DocumentError>,
    read_error: Option<DocumentError>,
}

impl ErrorProvider {
    fn new() -> Self {
        Self {
            inner: InMemoryDocumentProvider::new(),
            length_error: None,
            read_error: None,
        }
    }
}

impl DocumentProvider for ErrorProvider {
    fn length(&self, document: u64, version: u64) -> Result<u64, DocumentError> {
        if let Some(error) = &self.length_error {
            return Err(error.clone());
        }
        self.inner.length(document, version)
    }

    fn read(
        &self,
        document: u64,
        version: u64,
        offset: u64,
        buffer: &mut [u8],
    ) -> Result<usize, DocumentError> {
        if let Some(error) = &self.read_error {
            return Err(error.clone());
        }
        self.inner.read(document, version, offset, buffer)
    }
}

fn syntax_workspace(name: &str) -> (TestWorkspace, std::path::PathBuf) {
    let workspace = TestWorkspace::new(name);
    workspace.compile_c("syntax.c", "libfake_syntax.so", &[]);
    let manifest = workspace.write_manifest(
        "fake_syntax.toml",
        "fake_syntax",
        "1.0.0",
        "mixed",
        "libfake_syntax.so",
        "explicit",
        &[],
    );
    (workspace, manifest)
}

#[test]
fn syntax_edit_new_and_highlight_batch_helpers() {
    let edit = SyntaxEdit::new(3, 1, 4, 7);
    assert_eq!(edit.version, 3);
    assert_eq!(edit.start_byte, 1);
    assert_eq!(edit.old_end_byte, 4);
    assert_eq!(edit.new_end_byte, 7);
    assert_eq!(edit, edit);

    let batch = HighlightBatch {
        spans: vec![HighlightSpan {
            start_byte: 1,
            end_byte: 4,
            highlight_id: 0,
            flags: 0,
        }],
        names: vec!["function".to_owned()],
    };
    assert_eq!(batch.name_for(&batch.spans[0]), Some("function"));
    let missing = HighlightSpan {
        start_byte: 0,
        end_byte: 1,
        highlight_id: 4,
        flags: 0,
    };
    assert_eq!(batch.name_for(&missing), None);
    let empty = HighlightBatch::default();
    assert!(empty.spans.is_empty());
    assert!(empty.names.is_empty());
}

#[test]
fn fake_syntax_plugin_safe_wrapper_and_document_errors() {
    let (_workspace, manifest) = syntax_workspace("fake_syntax");
    let mut runtime = PluginRuntime::new();
    runtime
        .register_document(7, 1, b"hello world".to_vec())
        .expect("register version 1");
    runtime
        .register_document(7, 2, b"hello brave world".to_vec())
        .expect("register version 2");
    runtime.load_manifest(&manifest).expect("load fake syntax");
    runtime
        .activate("fake_syntax")
        .expect("activate fake syntax");
    assert_eq!(
        runtime.find_language("fake").expect("fake language").id,
        "fake"
    );

    let service = runtime.syntax_service().expect("syntax service");
    assert_eq!(service.plugin_id(), "fake_syntax");
    assert!(service.is_available());
    let cloned = service.clone();
    assert_eq!(cloned.plugin_id(), service.plugin_id());

    let mut session = service
        .create_session("fake", 7, 1)
        .expect("create session");
    assert_eq!(session.document(), 7);
    let debug = format!("{session:?}");
    assert!(debug.contains("fake_syntax"));
    assert!(debug.contains("document: 7"));
    let batch = session.highlight(1, 0..5).expect("initial highlight");
    assert_eq!(batch.spans.len(), 1);
    assert_eq!(batch.spans[0].start_byte, 0);
    assert_eq!(batch.spans[0].end_byte, 1);
    assert_eq!(batch.name_for(&batch.spans[0]), Some("keyword"));
    let empty = session.highlight(1, 0..0).expect("empty highlight");
    assert!(empty.spans.is_empty());
    assert!(empty.names.is_empty());

    session
        .apply_edit(SyntaxEdit::new(2, 5, 5, 11))
        .expect("apply edit");
    let batch = session.highlight(2, 0..17).expect("post-edit highlight");
    assert_eq!(batch.spans.len(), 1);
    assert_eq!(batch.name_for(&batch.spans[0]), Some("keyword"));
    assert!(matches!(
        session.highlight(1, 0..5),
        Err(RuntimeError::PluginStatus { status, .. }) if status == ManjaStatus::INVALID_ARGUMENT
    ));
    let error = session
        .apply_edit(SyntaxEdit::new(2, 0, 100, 100))
        .expect_err("edit range beyond document");
    assert!(matches!(
        error,
        RuntimeError::PluginStatus {
            ref operation,
            status,
            ..
        } if operation == "apply_edit" && status == ManjaStatus::INVALID_ARGUMENT
    ));
    drop(session);

    let error = service
        .create_session("fake", 7, 99)
        .expect_err("unknown version must fail");
    assert!(matches!(
        error,
        RuntimeError::PluginStatus { status, .. } if status == ManjaStatus::NOT_FOUND
    ));
    let error = service
        .create_session("unknown", 7, 1)
        .expect_err("unknown language must fail");
    assert!(matches!(
        error,
        RuntimeError::PluginStatus { status, .. } if status == ManjaStatus::NOT_FOUND
    ));
    let error = service
        .create_session("", 7, 1)
        .expect_err("empty language must fail");
    assert!(matches!(error, RuntimeError::InvalidArgument { .. }));

    let mut session = service
        .create_session("fake", 7, 1)
        .expect("create session again");
    let reversed_start = 5_u64;
    let reversed_end = 2_u64;
    assert!(matches!(
        session.highlight(1, reversed_start..reversed_end),
        Err(RuntimeError::InvalidArgument { .. })
    ));
    let error = session
        .highlight(1, 0..99)
        .expect_err("range beyond document");
    assert!(matches!(
        error,
        RuntimeError::PluginStatus { status, .. } if status == ManjaStatus::INVALID_ARGUMENT
    ));
    assert!(matches!(
        session.apply_edit(SyntaxEdit::new(2, 5, 2, 9)),
        Err(RuntimeError::InvalidArgument { .. })
    ));
    assert!(matches!(
        session.apply_edit(SyntaxEdit::new(2, 5, 5, 4)),
        Err(RuntimeError::InvalidArgument { .. })
    ));
    assert!(matches!(
        session.apply_edit(SyntaxEdit::new(2, 5, 5, 5)),
        Ok(())
    ));

    runtime.shutdown().expect("shutdown");
    assert!(!service.is_available());
    assert!(!cloned.is_available());
    assert!(matches!(
        service.create_session("fake", 7, 1),
        Err(RuntimeError::InvalidState { .. })
    ));
    assert!(matches!(
        session.apply_edit(SyntaxEdit::new(2, 0, 0, 0)),
        Err(RuntimeError::InvalidState { .. })
    ));
    assert!(matches!(
        session.highlight(1, 0..1),
        Err(RuntimeError::InvalidState { .. })
    ));
    drop(session);
}

#[test]
fn require_syntax_service_returns_error_until_registered() {
    let mut runtime = PluginRuntime::new();
    assert!(runtime.syntax_service().is_none());
    let error = runtime
        .require_syntax_service()
        .err()
        .expect("missing syntax service must fail");
    match error {
        RuntimeError::InvalidState { message } => {
            assert!(message.contains("syntax service"));
        }
        other => panic!("unexpected error: {other:?}"),
    }
    let (_workspace, manifest) = syntax_workspace("require_syntax");
    runtime.load_manifest(&manifest).expect("load");
    runtime.activate("fake_syntax").expect("activate");
    let service = runtime.require_syntax_service().expect("service");
    assert_eq!(service.plugin_id(), "fake_syntax");
    assert!(service.is_available());
}

#[test]
fn custom_document_provider_is_used_from_callbacks() {
    let (_workspace, manifest) = syntax_workspace("custom_provider");
    let provider = Arc::new(CountingProvider::new());
    provider.inner.insert(11, 3, b"custom document".to_vec());
    let mut runtime = PluginRuntime::with_document_provider(provider.clone());
    assert!(matches!(
        runtime.register_document(11, 4, b"x".to_vec()),
        Err(RuntimeError::InvalidState { .. })
    ));
    runtime.load_manifest(&manifest).expect("load fake syntax");
    runtime
        .activate("fake_syntax")
        .expect("activate fake syntax");
    let service = runtime.syntax_service().expect("service");
    let mut session = service
        .create_session("fake", 11, 3)
        .expect("create session with custom provider");
    let batch = session.highlight(3, 0..6).expect("highlight custom");
    assert_eq!(batch.spans.len(), 1);
    drop(session);
    assert!(provider.length_calls.load(Ordering::SeqCst) >= 1);
    assert!(provider.read_calls.load(Ordering::SeqCst) >= 1);
}

#[test]
fn custom_provider_errors_map_to_statuses_from_plugin_callbacks() {
    let (_workspace, manifest) = syntax_workspace("provider_errors");

    let provider = Arc::new(ErrorProvider::new());
    provider.inner.insert(5, 1, b"hello".to_vec());
    let mut runtime = PluginRuntime::with_document_provider(provider.clone());
    runtime.load_manifest(&manifest).expect("load");
    runtime.activate("fake_syntax").expect("activate");
    let service = runtime.syntax_service().expect("service");

    let mut session = service
        .create_session("fake", 5, 1)
        .expect("session for read error tests");
    provider.inner.remove_document(5);
    let error = session
        .highlight(1, 0..2)
        .expect_err("missing document on read");
    assert!(matches!(
        error,
        RuntimeError::PluginStatus { status, .. } if status == ManjaStatus::NOT_FOUND
    ));
    provider.inner.insert(5, 1, b"hello".to_vec());

    let provider = Arc::new(ErrorProvider {
        inner: InMemoryDocumentProvider::new(),
        length_error: Some(DocumentError::Unavailable),
        read_error: None,
    });
    runtime.set_document_provider(provider);
    let error = service
        .create_session("fake", 5, 1)
        .expect_err("unavailable provider on length");
    assert!(matches!(
        error,
        RuntimeError::PluginStatus { status, .. } if status == ManjaStatus::UNSUPPORTED
    ));

    let provider = Arc::new(ErrorProvider {
        inner: InMemoryDocumentProvider::new(),
        length_error: Some(DocumentError::InvalidRange),
        read_error: None,
    });
    runtime.register_document_provider(provider);
    let error = service
        .create_session("fake", 5, 1)
        .expect_err("invalid range provider on length");
    assert!(matches!(
        error,
        RuntimeError::PluginStatus { status, .. } if status == ManjaStatus::INVALID_ARGUMENT
    ));

    let provider = Arc::new(ErrorProvider {
        inner: InMemoryDocumentProvider::new(),
        length_error: None,
        read_error: Some(DocumentError::Failure("offline".to_owned())),
    });
    provider.inner.insert(5, 1, b"hello".to_vec());
    runtime.set_document_provider(provider);
    let mut session = service
        .create_session("fake", 5, 1)
        .expect("session for read failure");
    let error = session.highlight(1, 0..2).expect_err("failure on read");
    assert!(matches!(
        error,
        RuntimeError::PluginStatus { status, .. } if status == ManjaStatus::INTERNAL
    ));
    runtime.shutdown().expect("shutdown");
}

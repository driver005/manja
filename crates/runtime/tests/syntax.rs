use std::sync::Arc;
use std::sync::atomic::Ordering;

use abi::{LanguageService, ManjaStatus, SyntaxService};
use runtime::{PluginRuntime, RuntimeError};

use support::{
    TestDocumentService, TestWorkspace, language_descriptor, language_info,
    register_document_plugin, syntax_apply_edit, syntax_create_session, syntax_destroy_session,
    syntax_highlight, synthetic_language_descriptor,
};

mod support;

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

fn activate_document_service(runtime: &mut PluginRuntime, service: &Arc<TestDocumentService>) {
    register_document_plugin(runtime, "doc.host", Arc::clone(service));
    runtime
        .activate("doc.host")
        .expect("activate document host plugin");
}

#[test]
fn fake_syntax_plugin_compute_flow_and_document_errors() {
    let (_workspace, manifest) = syntax_workspace("fake_syntax");
    let mut runtime = PluginRuntime::new();
    let documents = Arc::new(TestDocumentService::new());
    documents.insert(7, 1, b"hello world".to_vec());
    documents.insert(7, 2, b"hello brave world".to_vec());
    activate_document_service(&mut runtime, &documents);
    runtime.load_manifest(&manifest).expect("load fake syntax");
    runtime
        .activate("fake_syntax")
        .expect("activate fake syntax");
    let language_service = runtime
        .service::<LanguageService>()
        .expect("fake language service");
    assert_eq!(language_service.plugin_id(), "fake_syntax");
    let language = language_info(&language_service);
    assert_eq!(language.id, "fake");
    assert_eq!(language.display_name, "Fake Syntax");
    let descriptor = language_descriptor(&language_service);

    let service = runtime.service::<SyntaxService>().expect("syntax service");
    assert_eq!(service.plugin_id(), "fake_syntax");
    assert!(service.is_available());
    let cloned = service.clone();
    assert_eq!(cloned.plugin_id(), service.plugin_id());

    let session = syntax_create_session(&service, descriptor, 7, 1).expect("create session");
    let highlight = syntax_highlight(&service, session, 7, 1, 0, 5).expect("highlight");
    assert_eq!(highlight.spans.len(), 1);
    assert_eq!(highlight.spans[0].0, 0);
    assert_eq!(highlight.spans[0].1, 1);
    assert_eq!(highlight.names, vec!["keyword"]);
    let empty = syntax_highlight(&service, session, 7, 1, 0, 0).expect("empty highlight");
    assert!(empty.spans.is_empty());
    assert!(empty.names.is_empty());

    syntax_apply_edit(&service, session, 7, 2, 5, 5, 11).expect("apply edit");
    let highlight = syntax_highlight(&service, session, 7, 2, 0, 17).expect("post-edit highlight");
    assert_eq!(highlight.spans.len(), 1);
    assert_eq!(highlight.names, vec!["keyword"]);
    let stale = syntax_highlight(&service, session, 7, 1, 0, 5)
        .expect_err("stale document version must fail");
    assert!(matches!(
        stale,
        RuntimeError::PluginStatus { ref operation, status, .. }
            if operation == "compute" && status == ManjaStatus::INVALID_ARGUMENT
    ));
    let error = syntax_apply_edit(&service, session, 7, 2, 0, 100, 100)
        .expect_err("edit range beyond document");
    assert!(matches!(
        error,
        RuntimeError::PluginStatus {
            ref operation,
            status,
            ..
        } if operation == "compute" && status == ManjaStatus::INVALID_ARGUMENT
    ));
    syntax_destroy_session(&service, session).expect("destroy session");

    let error =
        syntax_create_session(&service, descriptor, 7, 99).expect_err("unknown version must fail");
    assert!(matches!(
        error,
        RuntimeError::PluginStatus { status, .. } if status == ManjaStatus::NOT_FOUND
    ));
    let unknown = synthetic_language_descriptor("unknown");
    let error =
        syntax_create_session(&service, &unknown, 7, 1).expect_err("unknown language must fail");
    assert!(matches!(
        error,
        RuntimeError::PluginStatus { status, .. } if status == ManjaStatus::NOT_FOUND
    ));
    let empty = synthetic_language_descriptor("");
    let error = syntax_create_session(&service, &empty, 7, 1)
        .expect_err("empty language must fail in plugin");
    assert!(matches!(
        error,
        RuntimeError::PluginStatus { status, .. } if status == ManjaStatus::NOT_FOUND
    ));

    let session = syntax_create_session(&service, descriptor, 7, 1).expect("create session again");
    let reversed = syntax_highlight(&service, session, 7, 1, 5, 2)
        .expect_err("reversed range must fail in plugin");
    assert!(matches!(
        reversed,
        RuntimeError::PluginStatus { status, .. } if status == ManjaStatus::INVALID_ARGUMENT
    ));
    let error =
        syntax_highlight(&service, session, 7, 1, 0, 99).expect_err("range beyond document");
    assert!(matches!(
        error,
        RuntimeError::PluginStatus { status, .. } if status == ManjaStatus::INVALID_ARGUMENT
    ));
    let error =
        syntax_apply_edit(&service, session, 7, 2, 5, 2, 9).expect_err("old end before start");
    assert!(matches!(
        error,
        RuntimeError::PluginStatus { status, .. } if status == ManjaStatus::INVALID_ARGUMENT
    ));
    let error =
        syntax_apply_edit(&service, session, 7, 2, 5, 5, 4).expect_err("new end before start");
    assert!(matches!(
        error,
        RuntimeError::PluginStatus { status, .. } if status == ManjaStatus::INVALID_ARGUMENT
    ));
    syntax_apply_edit(&service, session, 7, 2, 5, 5, 5).expect("no-op edit");

    runtime.shutdown().expect("shutdown");
    assert!(!service.is_available());
    assert!(!cloned.is_available());
    assert!(matches!(
        syntax_create_session(&service, descriptor, 7, 1),
        Err(RuntimeError::InvalidState { .. })
    ));
    assert!(matches!(
        syntax_apply_edit(&service, session, 7, 2, 0, 0, 0),
        Err(RuntimeError::InvalidState { .. })
    ));
    assert!(matches!(
        syntax_highlight(&service, session, 7, 1, 0, 1),
        Err(RuntimeError::InvalidState { .. })
    ));
    assert!(matches!(
        syntax_destroy_session(&service, session),
        Err(RuntimeError::InvalidState { .. })
    ));
}

#[test]
fn require_service_returns_error_until_registered() {
    let mut runtime = PluginRuntime::new();
    assert!(runtime.service::<SyntaxService>().is_none());
    let error = runtime
        .require_service::<SyntaxService>()
        .err()
        .expect("missing syntax service must fail");
    match error {
        RuntimeError::InvalidState { message } => {
            assert!(message.contains("service"));
        }
        other => panic!("unexpected error: {other:?}"),
    }
    let (_workspace, manifest) = syntax_workspace("require_syntax");
    runtime.load_manifest(&manifest).expect("load");
    runtime.activate("fake_syntax").expect("activate");
    let service = runtime.require_service::<SyntaxService>().expect("service");
    assert_eq!(service.plugin_id(), "fake_syntax");
    assert!(service.is_available());
}

#[test]
fn syntax_plugin_reads_documents_through_document_service_plugin() {
    let (_workspace, manifest) = syntax_workspace("document_service_syntax");
    let documents = Arc::new(TestDocumentService::new());
    documents.insert(11, 3, b"custom document".to_vec());
    let mut runtime = PluginRuntime::new();
    activate_document_service(&mut runtime, &documents);
    runtime.load_manifest(&manifest).expect("load fake syntax");
    runtime
        .activate("fake_syntax")
        .expect("activate fake syntax");
    let language_service = runtime
        .service::<LanguageService>()
        .expect("language service");
    let descriptor = language_descriptor(&language_service);
    let service = runtime.service::<SyntaxService>().expect("service");
    let session = syntax_create_session(&service, descriptor, 11, 3)
        .expect("create session through document service");
    let highlight = syntax_highlight(&service, session, 11, 3, 0, 6).expect("highlight custom");
    assert_eq!(highlight.spans.len(), 1);
    syntax_destroy_session(&service, session).expect("destroy session");
    assert!(documents.length_calls.load(Ordering::SeqCst) >= 1);
    assert!(documents.read_calls.load(Ordering::SeqCst) >= 1);
    runtime.shutdown().expect("shutdown");
}

#[test]
fn document_service_errors_and_cleanup_flow_through_syntax_callbacks() {
    let (_workspace, manifest) = syntax_workspace("document_service_errors");
    let documents = Arc::new(TestDocumentService::new());
    documents.insert(5, 1, b"hello".to_vec());
    let mut runtime = PluginRuntime::new();
    activate_document_service(&mut runtime, &documents);
    runtime.load_manifest(&manifest).expect("load");
    runtime.activate("fake_syntax").expect("activate");
    let language_service = runtime
        .service::<LanguageService>()
        .expect("language service");
    let descriptor = language_descriptor(&language_service);
    let service = runtime.service::<SyntaxService>().expect("service");

    let session =
        syntax_create_session(&service, descriptor, 5, 1).expect("session for read error tests");
    documents.remove_document(5);
    let error =
        syntax_highlight(&service, session, 5, 1, 0, 2).expect_err("missing document on read");
    assert!(matches!(
        error,
        RuntimeError::PluginStatus { status, .. } if status == ManjaStatus::NOT_FOUND
    ));
    documents.insert(5, 1, b"hello".to_vec());

    documents.set_length_error(Some(ManjaStatus::UNSUPPORTED));
    let error =
        syntax_create_session(&service, descriptor, 5, 1).expect_err("unsupported document length");
    assert!(matches!(
        error,
        RuntimeError::PluginStatus { status, .. } if status == ManjaStatus::UNSUPPORTED
    ));

    documents.set_length_error(Some(ManjaStatus::INVALID_ARGUMENT));
    let error = syntax_create_session(&service, descriptor, 5, 1)
        .expect_err("invalid document length range");
    assert!(matches!(
        error,
        RuntimeError::PluginStatus { status, .. } if status == ManjaStatus::INVALID_ARGUMENT
    ));

    documents.set_length_error(Some(12345));
    let error = syntax_create_session(&service, descriptor, 5, 1)
        .expect_err("foreign status maps to internal");
    assert!(matches!(
        error,
        RuntimeError::PluginStatus { status, .. } if status == ManjaStatus::INTERNAL
    ));

    documents.set_length_error(None);
    documents.set_read_error(Some(ManjaStatus::INTERNAL));
    let session =
        syntax_create_session(&service, descriptor, 5, 1).expect("session for read failure");
    let error = syntax_highlight(&service, session, 5, 1, 0, 2).expect_err("failure on read");
    assert!(matches!(
        error,
        RuntimeError::PluginStatus { status, .. } if status == ManjaStatus::INTERNAL
    ));
    documents.set_read_error(None);

    runtime
        .deactivate("doc.host")
        .expect("deactivate document service plugin");
    let error = syntax_create_session(&service, descriptor, 5, 1)
        .expect_err("no document service returns invalid state");
    assert!(matches!(
        error,
        RuntimeError::PluginStatus { status, .. } if status == ManjaStatus::INVALID_STATE
    ));
    let error = syntax_highlight(&service, session, 5, 1, 0, 2)
        .expect_err("no document service on read returns invalid state");
    assert!(matches!(
        error,
        RuntimeError::PluginStatus { status, .. } if status == ManjaStatus::INVALID_STATE
    ));
    runtime.shutdown().expect("shutdown");
}

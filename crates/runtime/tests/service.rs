use std::sync::Arc;
use std::sync::atomic::Ordering;

use abi::{
    DocumentCall, DocumentReply, DocumentService, LanguageService, MAX_STRING_BYTES, ManjaStatus,
    SyntaxService,
};
use runtime::{PluginRuntime, RuntimeError};

use support::{
    TestDocumentService, TestHostPlugin, TestWorkspace, language_descriptor,
    register_document_plugin, syntax_create_session, syntax_destroy_session,
    synthetic_language_descriptor,
};

mod support;

fn activate_document_service(runtime: &mut PluginRuntime, service: Arc<TestDocumentService>) {
    register_document_plugin(runtime, "doc.host", service);
    runtime
        .activate("doc.host")
        .expect("activate document host plugin");
}

#[test]
fn generic_registry_coexists_wrong_type_lookup_and_cleanup() {
    let workspace = TestWorkspace::new("generic_registry");
    workspace.compile_c("syntax.c", "libfake_syntax.so", &[]);
    let manifest = workspace.write_manifest(
        "syntax.toml",
        "fake_syntax",
        "1.0.0",
        "mixed",
        "libfake_syntax.so",
        "explicit",
        &[],
    );
    let mut runtime = PluginRuntime::new();
    assert!(runtime.service::<SyntaxService>().is_none());
    assert!(runtime.service::<DocumentService>().is_none());
    assert!(matches!(
        runtime.require_service::<SyntaxService>(),
        Err(RuntimeError::InvalidState { .. })
    ));

    let documents = Arc::new(TestDocumentService::new());
    documents.insert(7, 1, b"hello".to_vec());
    activate_document_service(&mut runtime, Arc::clone(&documents));
    let document_service = runtime
        .service::<DocumentService>()
        .expect("document service");
    assert_eq!(document_service.plugin_id(), "doc.host");
    assert!(document_service.is_available());
    assert!(runtime.service::<SyntaxService>().is_none());
    assert!(matches!(
        runtime.require_service::<SyntaxService>(),
        Err(RuntimeError::InvalidState { .. })
    ));

    runtime
        .load_manifest(&manifest)
        .expect("load syntax plugin");
    runtime
        .activate("fake_syntax")
        .expect("activate syntax plugin");
    let syntax_service = runtime.service::<SyntaxService>().expect("syntax service");
    assert_eq!(syntax_service.plugin_id(), "fake_syntax");
    assert!(syntax_service.is_available());
    assert!(runtime.service::<DocumentService>().is_some());

    runtime
        .deactivate("fake_syntax")
        .expect("deactivate syntax plugin");
    assert!(runtime.service::<SyntaxService>().is_none());
    assert!(!syntax_service.is_available());
    assert!(runtime.service::<DocumentService>().is_some());
    assert!(document_service.is_available());
    let descriptor = synthetic_language_descriptor("fake");
    assert!(matches!(
        syntax_create_session(&syntax_service, &descriptor, 7, 1),
        Err(RuntimeError::InvalidState { .. })
    ));

    runtime
        .deactivate("doc.host")
        .expect("deactivate document plugin");
    assert!(runtime.service::<DocumentService>().is_none());
    assert!(!document_service.is_available());
    assert!(matches!(
        document_service.compute(DocumentCall::Length {
            document: 7,
            version: 1
        }),
        Err(RuntimeError::InvalidState { .. })
    ));
}

#[test]
fn document_service_compute_dispatch_and_status_mapping() {
    let mut runtime = PluginRuntime::new();
    let documents = Arc::new(TestDocumentService::new());
    documents.insert(7, 1, b"hello".to_vec());
    activate_document_service(&mut runtime, Arc::clone(&documents));
    let service = runtime
        .service::<DocumentService>()
        .expect("document service");

    assert_eq!(
        service
            .compute(DocumentCall::Length {
                document: 7,
                version: 1
            })
            .expect("length reply"),
        DocumentReply::Length(5)
    );
    assert_eq!(
        service
            .compute(DocumentCall::Read {
                document: 7,
                version: 1,
                offset: 0,
                capacity: 3,
            })
            .expect("read reply"),
        DocumentReply::Read(b"hel".to_vec())
    );
    assert_eq!(
        service
            .compute(DocumentCall::Read {
                document: 7,
                version: 1,
                offset: 4,
                capacity: 10,
            })
            .expect("short read reply"),
        DocumentReply::Read(b"o".to_vec())
    );
    assert_eq!(
        service
            .compute(DocumentCall::Read {
                document: 7,
                version: 1,
                offset: 0,
                capacity: 0,
            })
            .expect("zero capacity read"),
        DocumentReply::Read(Vec::new())
    );
    let error = service
        .compute(DocumentCall::Read {
            document: 7,
            version: 1,
            offset: 0,
            capacity: MAX_STRING_BYTES + 1,
        })
        .expect_err("oversized capacity");
    assert_eq!(
        error,
        RuntimeError::PluginStatus {
            plugin: "doc.host".to_owned(),
            operation: "compute".to_owned(),
            status: ManjaStatus::LIMIT,
        }
    );
    let error = service
        .compute(DocumentCall::Length {
            document: 8,
            version: 1,
        })
        .expect_err("missing document");
    assert_eq!(
        error,
        RuntimeError::PluginStatus {
            plugin: "doc.host".to_owned(),
            operation: "compute".to_owned(),
            status: ManjaStatus::NOT_FOUND,
        }
    );
    let error = service
        .compute(DocumentCall::Read {
            document: 7,
            version: 1,
            offset: 99,
            capacity: 1,
        })
        .expect_err("offset beyond document");
    assert_eq!(
        error,
        RuntimeError::PluginStatus {
            plugin: "doc.host".to_owned(),
            operation: "compute".to_owned(),
            status: ManjaStatus::INVALID_ARGUMENT,
        }
    );

    documents.set_length_error(Some(ManjaStatus::UNSUPPORTED));
    let error = service
        .compute(DocumentCall::Length {
            document: 7,
            version: 1,
        })
        .expect_err("unsupported length");
    assert_eq!(
        error,
        RuntimeError::PluginStatus {
            plugin: "doc.host".to_owned(),
            operation: "compute".to_owned(),
            status: ManjaStatus::UNSUPPORTED,
        }
    );
    documents.set_length_error(None);
    documents.set_read_error(Some(ManjaStatus::INTERNAL));
    let error = service
        .compute(DocumentCall::Read {
            document: 7,
            version: 1,
            offset: 0,
            capacity: 1,
        })
        .expect_err("read internal error");
    assert_eq!(
        error,
        RuntimeError::PluginStatus {
            plugin: "doc.host".to_owned(),
            operation: "compute".to_owned(),
            status: ManjaStatus::INTERNAL,
        }
    );
    runtime.shutdown().expect("shutdown");
    assert!(runtime.service::<DocumentService>().is_none());
    assert!(!service.is_available());
}

#[test]
fn service_handle_clone_destroy_and_shared_registry_state() {
    let mut runtime = PluginRuntime::new();
    let documents = Arc::new(TestDocumentService::new());
    documents.insert(3, 1, b"abc".to_vec());
    activate_document_service(&mut runtime, Arc::clone(&documents));
    let service = runtime
        .service::<DocumentService>()
        .expect("document service");
    let cloned = service.clone();
    assert_eq!(cloned.plugin_id(), "doc.host");
    assert!(cloned.is_available());
    cloned.destroy();
    assert!(service.is_available());
    assert_eq!(
        service
            .compute(DocumentCall::Length {
                document: 3,
                version: 1
            })
            .expect("compute after clone destroy"),
        DocumentReply::Length(3)
    );
    let replacement = runtime.service::<DocumentService>().expect("fresh handle");
    replacement.destroy();
    assert_eq!(
        service
            .compute(DocumentCall::Read {
                document: 3,
                version: 1,
                offset: 1,
                capacity: 2
            })
            .expect("compute after handle destroy"),
        DocumentReply::Read(b"bc".to_vec())
    );
    runtime
        .deactivate("doc.host")
        .expect("deactivate document service");
    assert!(runtime.service::<DocumentService>().is_none());
    assert!(!service.is_available());
    assert_eq!(
        service
            .compute(DocumentCall::Length {
                document: 3,
                version: 1
            })
            .expect_err("inactive handle"),
        RuntimeError::InvalidState {
            message: "service is no longer active".to_owned()
        }
    );
    service.destroy();
}

#[test]
fn activation_rollback_cleans_registered_service_and_allows_retry() {
    let mut runtime = PluginRuntime::new();
    let documents = Arc::new(TestDocumentService::new());
    documents.insert(1, 1, b"data".to_vec());
    let plugin = Arc::new(TestHostPlugin::new(Arc::clone(&documents)));
    plugin.fail_after_register.store(true, Ordering::SeqCst);
    runtime
        .register_host_plugin(TestHostPlugin::manifest("rollback.doc"), plugin.clone())
        .expect("register rollback plugin");
    let error = runtime
        .activate("rollback.doc")
        .expect_err("activation must fail after registration");
    assert!(matches!(
        error,
        RuntimeError::ActivationFailed { plugin, status }
            if plugin == "rollback.doc" && status == ManjaStatus::PLUGIN
    ));
    assert!(!runtime.plugin("rollback.doc").expect("plugin").active);
    assert!(runtime.service::<DocumentService>().is_none());
    assert_eq!(
        plugin.last_registration_status.load(Ordering::SeqCst),
        ManjaStatus::OK
    );

    plugin.fail_after_register.store(false, Ordering::SeqCst);
    runtime
        .activate("rollback.doc")
        .expect("activation retry succeeds");
    let service = runtime
        .service::<DocumentService>()
        .expect("registered after retry");
    assert_eq!(service.plugin_id(), "rollback.doc");
    assert!(service.is_available());
    assert_eq!(
        service
            .compute(DocumentCall::Length {
                document: 1,
                version: 1
            })
            .expect("compute after retry"),
        DocumentReply::Length(4)
    );

    let syntax_workspace = TestWorkspace::new("rollback_clear");
    syntax_workspace.compile_c("syntax.c", "libfake_syntax.so", &[]);
    let syntax_manifest = syntax_workspace.write_manifest(
        "syntax.toml",
        "fake_syntax",
        "1.0.0",
        "mixed",
        "libfake_syntax.so",
        "explicit",
        &[],
    );
    runtime
        .load_manifest(&syntax_manifest)
        .expect("load syntax plugin");
    runtime
        .activate("fake_syntax")
        .expect("activate syntax plugin");
    let syntax_service = runtime.service::<SyntaxService>().expect("syntax service");
    let language_service = runtime
        .service::<LanguageService>()
        .expect("language service");
    let descriptor = language_descriptor(&language_service);
    let session = syntax_create_session(&syntax_service, descriptor, 1, 1)
        .expect("syntax session before shutdown");
    runtime.shutdown().expect("shutdown clears registrations");
    assert!(runtime.service::<DocumentService>().is_none());
    assert!(runtime.service::<SyntaxService>().is_none());
    assert!(!service.is_available());
    assert!(!syntax_service.is_available());
    assert!(matches!(
        service.compute(DocumentCall::Length {
            document: 1,
            version: 1
        }),
        Err(RuntimeError::InvalidState { .. })
    ));
    assert!(matches!(
        syntax_destroy_session(&syntax_service, session),
        Err(RuntimeError::InvalidState { .. })
    ));
    assert!(matches!(
        syntax_create_session(&syntax_service, descriptor, 1, 1),
        Err(RuntimeError::InvalidState { .. })
    ));
}

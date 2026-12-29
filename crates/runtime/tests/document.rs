use std::sync::Arc;
use std::sync::atomic::Ordering;

use runtime::{
    ActivationPolicy, ManjaStatus, PluginKind, PluginManifest, PluginRuntime, RuntimeError,
};

use support::{TestDocumentService, TestHostPlugin, register_document_plugin};

mod support;

#[test]
fn host_plugin_registration_validation_and_metadata() {
    let mut runtime = PluginRuntime::new();
    let service = Arc::new(TestDocumentService::new());
    let plugin = register_document_plugin(&mut runtime, "doc.plugin", service);
    let info = runtime.plugin("doc.plugin").expect("host plugin metadata");
    assert_eq!(info.id, "doc.plugin");
    assert_eq!(info.version, "1.0.0");
    assert_eq!(info.kind, PluginKind::Document);
    assert_eq!(info.activation, ActivationPolicy::Explicit);
    assert!(info.dependencies.is_empty());
    assert!(info.extensions.is_empty());
    assert!(info.entry.is_none());
    assert!(!info.active);
    assert_eq!(runtime.plugins().len(), 1);
    assert_eq!(runtime.plugins()[0].id, "doc.plugin");
    assert_eq!(plugin.activate_calls.load(Ordering::SeqCst), 0);

    let duplicate = runtime
        .register_host_plugin(TestHostPlugin::manifest("doc.plugin"), plugin.clone())
        .expect_err("duplicate host plugin must fail");
    assert_eq!(
        duplicate,
        RuntimeError::DuplicatePlugin {
            id: "doc.plugin".to_owned()
        }
    );

    let bad_id = PluginManifest::new("bad id", "1.0.0", "1.0", PluginKind::Document);
    assert!(matches!(
        runtime.register_host_plugin(bad_id, plugin.clone()),
        Err(RuntimeError::Manifest { .. })
    ));
    let mut bad_version = TestHostPlugin::manifest("bad.version");
    bad_version.version = "1.0".to_owned();
    assert!(matches!(
        runtime.register_host_plugin(bad_version, plugin.clone()),
        Err(RuntimeError::Manifest { .. })
    ));
    let mut bad_api = TestHostPlugin::manifest("bad.api");
    bad_api.api_version = "bad".to_owned();
    assert!(matches!(
        runtime.register_host_plugin(bad_api, plugin.clone()),
        Err(RuntimeError::Manifest { .. })
    ));
    let incompatible_api = PluginManifest::new("future.api", "1.0.0", "2.0", PluginKind::Document);
    assert!(matches!(
        runtime.register_host_plugin(incompatible_api, plugin.clone()),
        Err(RuntimeError::AbiMismatch { .. })
    ));
    let mut bad_dependency = TestHostPlugin::manifest("bad.dependency");
    bad_dependency.dependencies = vec!["bad dep".to_owned()];
    assert!(matches!(
        runtime.register_host_plugin(bad_dependency, plugin.clone()),
        Err(RuntimeError::Manifest { .. })
    ));
    assert_eq!(runtime.plugins().len(), 1);

    runtime.shutdown().expect("shutdown");
    assert!(matches!(
        runtime.register_host_plugin(TestHostPlugin::manifest("late"), plugin),
        Err(RuntimeError::InvalidState { .. })
    ));
}

#[test]
fn host_plugin_lifecycle_order_dependencies_and_reactivation() {
    let mut runtime = PluginRuntime::new();
    let service = Arc::new(TestDocumentService::new());
    service.insert(7, 1, b"hello".to_vec());

    let consumer_service = Arc::new(TestDocumentService::new());
    let consumer = Arc::new(TestHostPlugin::new(consumer_service));
    consumer.register_service.store(false, Ordering::SeqCst);
    let mut consumer_manifest = TestHostPlugin::manifest("consumer");
    consumer_manifest.activation = ActivationPolicy::Lazy;
    consumer_manifest.dependencies = vec!["doc.plugin".to_owned()];
    runtime
        .register_host_plugin(consumer_manifest, consumer.clone())
        .expect("register consumer");
    let doc_plugin = register_document_plugin(&mut runtime, "doc.plugin", service);
    let mut eager_manifest = TestHostPlugin::manifest("eager.doc");
    eager_manifest.activation = ActivationPolicy::Eager;
    let eager_service = Arc::new(TestDocumentService::new());
    let eager = Arc::new(TestHostPlugin::new(eager_service));
    eager.register_service.store(false, Ordering::SeqCst);
    runtime
        .register_host_plugin(eager_manifest, eager.clone())
        .expect("register eager plugin");

    assert_eq!(
        runtime
            .activation_order("consumer")
            .expect("dependency order"),
        vec!["doc.plugin", "consumer"]
    );
    assert_eq!(
        runtime
            .plugins()
            .iter()
            .map(|plugin| plugin.id.as_str())
            .collect::<Vec<_>>(),
        vec!["consumer", "doc.plugin", "eager.doc"]
    );

    runtime.activate("consumer").expect("activate consumer");
    assert!(runtime.plugin("doc.plugin").expect("doc").active);
    assert!(runtime.plugin("consumer").expect("consumer").active);
    assert_eq!(doc_plugin.activate_calls.load(Ordering::SeqCst), 1);
    assert_eq!(
        doc_plugin.last_registration_status.load(Ordering::SeqCst),
        ManjaStatus::OK
    );
    assert_eq!(consumer.activate_calls.load(Ordering::SeqCst), 1);
    assert_eq!(
        consumer.last_registration_status.load(Ordering::SeqCst),
        ManjaStatus::OK
    );

    assert!(matches!(
        runtime.deactivate("doc.plugin"),
        Err(RuntimeError::InvalidState { message }) if message.contains("consumer")
    ));
    assert!(runtime.plugin("doc.plugin").expect("doc").active);

    runtime.activate_eager().expect("activate eager only");
    assert!(runtime.plugin("eager.doc").expect("eager").active);
    assert_eq!(eager.activate_calls.load(Ordering::SeqCst), 1);
    assert_eq!(doc_plugin.activate_calls.load(Ordering::SeqCst), 1);

    runtime.deactivate("consumer").expect("deactivate consumer");
    assert_eq!(consumer.deactivate_calls.load(Ordering::SeqCst), 1);
    assert!(runtime.plugin("doc.plugin").expect("doc").active);
    runtime
        .deactivate("doc.plugin")
        .expect("deactivate document plugin");
    assert_eq!(doc_plugin.deactivate_calls.load(Ordering::SeqCst), 1);
    assert!(!runtime.plugin("doc.plugin").expect("doc").active);

    runtime
        .activate("doc.plugin")
        .expect("reactivate document plugin");
    assert_eq!(doc_plugin.activate_calls.load(Ordering::SeqCst), 2);
    assert_eq!(
        doc_plugin.last_registration_status.load(Ordering::SeqCst),
        ManjaStatus::OK
    );

    runtime.shutdown().expect("shutdown");
    assert_eq!(doc_plugin.deactivate_calls.load(Ordering::SeqCst), 2);
    assert_eq!(eager.deactivate_calls.load(Ordering::SeqCst), 1);
    assert!(runtime.plugins().iter().all(|plugin| !plugin.active));
}

#[test]
fn duplicate_document_service_is_rejected_and_cleaned_on_deactivation() {
    let mut runtime = PluginRuntime::new();
    let first_service = Arc::new(TestDocumentService::new());
    let second_service = Arc::new(TestDocumentService::new());
    let first = register_document_plugin(&mut runtime, "first.doc", first_service);
    let second = register_document_plugin(&mut runtime, "second.doc", second_service);

    runtime.activate("first.doc").expect("activate first");
    assert_eq!(
        first.last_registration_status.load(Ordering::SeqCst),
        ManjaStatus::OK
    );
    let error = runtime
        .activate("second.doc")
        .expect_err("duplicate document service must fail activation");
    assert!(matches!(
        error,
        RuntimeError::ActivationFailed { plugin, status }
            if plugin == "second.doc" && status == ManjaStatus::ALREADY_EXISTS
    ));
    assert!(!runtime.plugin("second.doc").expect("second").active);
    assert_eq!(
        second.last_registration_status.load(Ordering::SeqCst),
        ManjaStatus::ALREADY_EXISTS
    );
    assert!(runtime.plugin("first.doc").expect("first").active);

    runtime
        .deactivate("first.doc")
        .expect("deactivate first removes service");
    runtime
        .activate("second.doc")
        .expect("second can register after cleanup");
    assert_eq!(
        second.last_registration_status.load(Ordering::SeqCst),
        ManjaStatus::OK
    );
    assert!(runtime.plugin("second.doc").expect("second").active);

    runtime.deactivate("second.doc").expect("deactivate second");
    runtime
        .activate("first.doc")
        .expect("first can re-register after second cleanup");
    assert_eq!(
        first.last_registration_status.load(Ordering::SeqCst),
        ManjaStatus::OK
    );
}

#[test]
fn host_plugin_activation_and_deactivation_failures_follow_lifecycle() {
    let mut runtime = PluginRuntime::new();
    let service = Arc::new(TestDocumentService::new());
    let failing = Arc::new(TestHostPlugin::new(service.clone()));
    failing
        .activation_status
        .store(ManjaStatus::PLUGIN, Ordering::SeqCst);
    runtime
        .register_host_plugin(TestHostPlugin::manifest("failing.doc"), failing.clone())
        .expect("register failing host plugin");
    let error = runtime
        .activate("failing.doc")
        .expect_err("activation must fail");
    assert!(matches!(
        error,
        RuntimeError::ActivationFailed { plugin, status }
            if plugin == "failing.doc" && status == ManjaStatus::PLUGIN
    ));
    assert!(!runtime.plugin("failing.doc").expect("failing").active);
    assert_eq!(failing.activate_calls.load(Ordering::SeqCst), 1);
    assert_eq!(failing.deactivate_calls.load(Ordering::SeqCst), 0);
    assert_eq!(
        failing.last_registration_status.load(Ordering::SeqCst),
        ManjaStatus::OK
    );

    failing
        .activation_status
        .store(ManjaStatus::OK, Ordering::SeqCst);
    failing
        .deactivation_status
        .store(ManjaStatus::PLUGIN, Ordering::SeqCst);
    runtime
        .activate("failing.doc")
        .expect("activation recovers");
    assert!(runtime.plugin("failing.doc").expect("failing").active);
    let error = runtime
        .deactivate("failing.doc")
        .expect_err("deactivation must report failure");
    assert!(matches!(
        error,
        RuntimeError::DeactivationFailed { plugin, status }
            if plugin == "failing.doc" && status == ManjaStatus::PLUGIN
    ));
    assert!(!runtime.plugin("failing.doc").expect("failing").active);
    assert_eq!(failing.deactivate_calls.load(Ordering::SeqCst), 1);

    failing
        .deactivation_status
        .store(ManjaStatus::OK, Ordering::SeqCst);
    runtime
        .activate("failing.doc")
        .expect("reactivate after failed deactivation");
    assert_eq!(failing.activate_calls.load(Ordering::SeqCst), 3);
}

#[test]
fn host_plugin_service_cleanup_occurs_on_shutdown_and_runtime_drop() {
    let mut runtime = PluginRuntime::new();
    let service = Arc::new(TestDocumentService::new());
    let plugin = register_document_plugin(&mut runtime, "doc.plugin", service.clone());
    runtime.activate("doc.plugin").expect("activate");
    runtime.shutdown().expect("shutdown");
    assert_eq!(plugin.deactivate_calls.load(Ordering::SeqCst), 1);
    assert!(!runtime.plugin("doc.plugin").expect("doc").active);

    let mut other_runtime = PluginRuntime::new();
    let second = Arc::new(TestHostPlugin::new(service));
    let mut manifest = TestHostPlugin::manifest("other.doc");
    manifest.activation = ActivationPolicy::Explicit;
    other_runtime
        .register_host_plugin(manifest, second.clone())
        .expect("register second runtime document plugin");
    other_runtime
        .activate("other.doc")
        .expect("activate second runtime document plugin");
    assert_eq!(second.deactivate_calls.load(Ordering::SeqCst), 0);
    drop(other_runtime);
    assert_eq!(second.deactivate_calls.load(Ordering::SeqCst), 1);
}

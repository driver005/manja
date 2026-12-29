use std::sync::Arc;

use abi::{LanguageService, ManjaStatus, SyntaxService};
use runtime::{ActivationPolicy, PluginKind, PluginRuntime, RuntimeError};

use support::{
    TestDocumentService, TestWorkspace, event_messages, language_descriptor,
    register_document_plugin, syntax_create_session, syntax_destroy_session,
};

mod support;

#[test]
fn activation_failure_cleans_partial_registrations() {
    let workspace = TestWorkspace::new("failing_plugin");
    workspace.compile_c("fail.c", "libfail.so", &[]);
    let manifest = workspace.write_manifest(
        "fail.toml",
        "fail_plugin",
        "1.0.0",
        "language",
        "libfail.so",
        "explicit",
        &[],
    );
    let mut runtime = PluginRuntime::new();
    runtime
        .load_manifest(&manifest)
        .expect("load failing plugin");
    let error = runtime
        .activate("fail_plugin")
        .expect_err("activation must fail");
    assert!(matches!(
        error,
        RuntimeError::ActivationFailed { plugin, status }
            if plugin == "fail_plugin" && status == ManjaStatus::PLUGIN
    ));
    assert!(!runtime.plugin("fail_plugin").expect("plugin").active);
    assert!(runtime.services::<LanguageService>().is_empty());
    assert!(runtime.service::<LanguageService>().is_none());
}

#[test]
fn dependency_order_cycles_missing_deps_and_reverse_deactivation() {
    let workspace = TestWorkspace::new("ordering_plugins");
    workspace.compile_record("liba.so", "a", 1);
    workspace.compile_record("libb.so", "b", 2);
    workspace.compile_record("libc.so", "c", 3);
    workspace.compile_record("libx.so", "x", 4);
    workspace.compile_record("liby.so", "y", 5);
    workspace.compile_record("libm.so", "m", 6);
    let manifest_a =
        workspace.write_manifest("a.toml", "a", "1.0.0", "general", "liba.so", "eager", &[]);
    let manifest_b = workspace.write_manifest(
        "b.toml",
        "b",
        "1.0.0",
        "general",
        "libb.so",
        "eager",
        &["a"],
    );
    let manifest_c = workspace.write_manifest(
        "c.toml",
        "c",
        "1.0.0",
        "general",
        "libc.so",
        "eager",
        &["b"],
    );
    let manifest_x = workspace.write_manifest(
        "x.toml",
        "x",
        "1.0.0",
        "general",
        "libx.so",
        "explicit",
        &["y"],
    );
    let manifest_y = workspace.write_manifest(
        "y.toml",
        "y",
        "1.0.0",
        "general",
        "liby.so",
        "explicit",
        &["x"],
    );
    let manifest_m = workspace.write_manifest(
        "m.toml",
        "m",
        "1.0.0",
        "general",
        "libm.so",
        "explicit",
        &["ghost"],
    );

    let mut runtime = PluginRuntime::new();
    for manifest in [&manifest_a, &manifest_b, &manifest_c] {
        runtime.load_manifest(manifest).expect("load order plugin");
    }
    assert_eq!(
        runtime.activation_order("c").expect("activation order"),
        vec!["a", "b", "c"]
    );
    assert!(event_messages(&runtime).is_empty());
    runtime.activate_eager().expect("activate eager");
    assert_eq!(
        event_messages(&runtime),
        vec!["activate-1", "activate-2", "activate-3"]
    );
    assert!(runtime.plugin("a").expect("a").active);
    assert!(runtime.plugin("b").expect("b").active);
    assert!(runtime.plugin("c").expect("c").active);

    runtime.shutdown().expect("shutdown");
    assert_eq!(
        event_messages(&runtime),
        vec![
            "activate-1",
            "activate-2",
            "activate-3",
            "deactivate-3",
            "deactivate-2",
            "deactivate-1",
        ]
    );
    assert!(!runtime.plugin("a").expect("a").active);
    runtime.shutdown().expect("idempotent shutdown");

    let mut cyclic = PluginRuntime::new();
    cyclic.load_manifest(&manifest_x).expect("load x");
    cyclic.load_manifest(&manifest_y).expect("load y");
    assert!(event_messages(&cyclic).is_empty());
    assert!(matches!(
        cyclic.activate("x"),
        Err(RuntimeError::DependencyCycle { chain }) if chain == vec!["x", "y", "x"]
    ));
    assert!(event_messages(&cyclic).is_empty());
    assert!(matches!(
        cyclic.activation_order("x"),
        Err(RuntimeError::DependencyCycle { chain }) if chain == vec!["x", "y", "x"]
    ));

    let mut missing = PluginRuntime::new();
    missing.load_manifest(&manifest_m).expect("load m");
    assert!(matches!(
        missing.activate("m"),
        Err(RuntimeError::MissingDependency { plugin, dependency })
            if plugin == "m" && dependency == "ghost"
    ));
    assert!(!missing.plugin("m").expect("m").active);
    assert!(event_messages(&missing).is_empty());
    assert!(matches!(
        missing.activation_order("m"),
        Err(RuntimeError::MissingDependency { plugin, dependency })
            if plugin == "m" && dependency == "ghost"
    ));
}

#[test]
fn activation_order_diamond_nested_cycle_and_metadata() {
    let workspace = TestWorkspace::new("ordering_metadata");
    for (name, number) in [("a", 1), ("b", 2), ("c", 3), ("d", 4)] {
        workspace.compile_record(&format!("lib{name}.so"), name, number);
    }
    let manifest_a = workspace.write_manifest(
        "a.toml",
        "a",
        "1.0.0",
        "general",
        "liba.so",
        "explicit",
        &[],
    );
    let manifest_b = workspace.write_manifest(
        "b.toml",
        "b",
        "1.0.0",
        "language",
        "libb.so",
        "lazy",
        &["a"],
    );
    let manifest_c = workspace.write_manifest(
        "c.toml",
        "c",
        "1.0.0",
        "syntax",
        "libc.so",
        "explicit",
        &["a"],
    );
    let manifest_d = workspace.write_manifest(
        "d.toml",
        "d",
        "1.0.0",
        "mixed",
        "libd.so",
        "eager",
        &["b", "c"],
    );
    let mut runtime = PluginRuntime::new();
    for manifest in [&manifest_d, &manifest_a, &manifest_b, &manifest_c] {
        runtime.load_manifest(manifest).expect("load plugin");
    }
    assert_eq!(
        runtime.activation_order("d").expect("diamond order"),
        vec!["a", "b", "c", "d"]
    );
    assert!(matches!(
        runtime.activation_order("missing"),
        Err(RuntimeError::UnknownPlugin { id }) if id == "missing"
    ));

    let plugins = runtime.plugins();
    assert_eq!(
        plugins
            .iter()
            .map(|plugin| plugin.id.as_str())
            .collect::<Vec<_>>(),
        vec!["d", "a", "b", "c"]
    );
    let d = runtime.plugin("d").expect("d metadata");
    assert_eq!(d.version, "1.0.0");
    assert_eq!(d.kind, PluginKind::Mixed);
    assert_eq!(d.activation, ActivationPolicy::Eager);
    assert!(!d.active);
    assert_eq!(d.dependencies, vec!["b", "c"]);
    assert_eq!(d.extensions, vec!["fixture"]);
    assert_eq!(d.entry, Some(workspace.dir.join("libd.so")));
    assert_eq!(runtime.plugin("b").expect("b").kind, PluginKind::Language);
    assert_eq!(
        runtime.plugin("b").expect("b").activation,
        ActivationPolicy::Lazy
    );
    assert_eq!(runtime.plugin("c").expect("c").kind, PluginKind::Syntax);
    assert!(runtime.plugin("unknown").is_none());

    workspace.compile_record("libz.so", "z", 5);
    workspace.compile_record("liby.so", "y", 6);
    let mut nested = PluginRuntime::new();
    let manifest_cycle_x = workspace.write_manifest(
        "cycle_x.toml",
        "d",
        "1.0.0",
        "general",
        "libd.so",
        "explicit",
        &["z"],
    );
    let manifest_cycle_z = workspace.write_manifest(
        "cycle_z.toml",
        "z",
        "1.0.0",
        "general",
        "libz.so",
        "explicit",
        &["y"],
    );
    let manifest_cycle_y = workspace.write_manifest(
        "cycle_y.toml",
        "y",
        "1.0.0",
        "general",
        "liby.so",
        "explicit",
        &["d"],
    );
    nested
        .load_manifest(&manifest_cycle_x)
        .expect("load x cycle");
    nested
        .load_manifest(&manifest_cycle_z)
        .expect("load z cycle");
    nested
        .load_manifest(&manifest_cycle_y)
        .expect("load y cycle");
    assert!(matches!(
        nested.activation_order("d"),
        Err(RuntimeError::DependencyCycle { chain })
            if chain == vec!["d", "z", "y", "d"]
    ));
}

#[test]
fn activate_unknown_idempotence_reactivation_logs_and_clear() {
    let workspace = TestWorkspace::new("activate_logs");
    workspace.compile_record("librecord.so", "record", 1);
    let manifest = workspace.write_manifest(
        "record.toml",
        "record",
        "1.0.0",
        "general",
        "librecord.so",
        "explicit",
        &[],
    );
    let mut runtime = PluginRuntime::new();
    assert!(runtime.plugins().is_empty());
    assert!(runtime.services::<LanguageService>().is_empty());
    runtime.activate_all().expect("empty activate all");
    runtime.activate_eager().expect("empty activate eager");
    assert!(matches!(
        runtime.activate("missing"),
        Err(RuntimeError::UnknownPlugin { id }) if id == "missing"
    ));
    assert!(matches!(
        runtime.deactivate("missing"),
        Err(RuntimeError::UnknownPlugin { id }) if id == "missing"
    ));

    runtime.load_manifest(&manifest).expect("load record");
    runtime.activate("record").expect("activate");
    assert!(runtime.plugin("record").expect("record").active);
    runtime.activate("record").expect("idempotent activate");
    assert_eq!(event_messages(&runtime), vec!["activate-1"]);

    let logs = runtime.logs();
    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].level, 1);
    assert_eq!(logs[0].plugin_id.as_deref(), Some("record"));
    assert_eq!(logs[0].message, "activate-1");
    runtime.clear_logs();
    assert!(runtime.logs().is_empty());

    runtime.deactivate("record").expect("deactivate");
    assert!(!runtime.plugin("record").expect("record").active);
    runtime
        .deactivate("record")
        .expect("inactive deactivate no-op");
    assert_eq!(event_messages(&runtime), vec!["deactivate-1"]);

    runtime.activate("record").expect("reactivate");
    assert!(runtime.plugin("record").expect("record").active);
    assert_eq!(event_messages(&runtime), vec!["deactivate-1", "activate-1"]);
}

#[test]
fn activate_eager_and_activate_all_resolve_dependencies() {
    let workspace = TestWorkspace::new("eager_all");
    for (id, number) in [("a", 1), ("b", 2), ("c", 3), ("d", 4)] {
        workspace.compile_record(&format!("lib{id}.so"), id, number);
    }
    let manifest_a = workspace.write_manifest(
        "a.toml",
        "a",
        "1.0.0",
        "general",
        "liba.so",
        "explicit",
        &[],
    );
    let manifest_b =
        workspace.write_manifest("b.toml", "b", "1.0.0", "general", "libb.so", "lazy", &["a"]);
    let manifest_c = workspace.write_manifest(
        "c.toml",
        "c",
        "1.0.0",
        "general",
        "libc.so",
        "eager",
        &["b"],
    );
    let manifest_d = workspace.write_manifest(
        "d.toml",
        "d",
        "1.0.0",
        "general",
        "libd.so",
        "explicit",
        &["c"],
    );
    let mut runtime = PluginRuntime::new();
    for manifest in [&manifest_a, &manifest_b, &manifest_c, &manifest_d] {
        runtime.load_manifest(manifest).expect("load");
    }
    runtime.activate_eager().expect("activate eager");
    assert_eq!(
        event_messages(&runtime),
        vec!["activate-1", "activate-2", "activate-3"]
    );
    assert!(runtime.plugin("a").expect("a").active);
    assert!(runtime.plugin("b").expect("b").active);
    assert!(runtime.plugin("c").expect("c").active);
    assert!(!runtime.plugin("d").expect("d").active);

    runtime.activate_eager().expect("eager idempotent");
    assert_eq!(
        event_messages(&runtime),
        vec!["activate-1", "activate-2", "activate-3"]
    );
    runtime.activate_all().expect("activate all");
    assert_eq!(
        event_messages(&runtime),
        vec!["activate-1", "activate-2", "activate-3", "activate-4"]
    );
    runtime.activate_all().expect("activate all idempotent");
    assert_eq!(
        event_messages(&runtime),
        vec!["activate-1", "activate-2", "activate-3", "activate-4"]
    );

    workspace.compile_record("libm.so", "m", 5);
    let manifest_m = workspace.write_manifest(
        "m.toml",
        "m",
        "1.0.0",
        "general",
        "libm.so",
        "explicit",
        &["ghost"],
    );
    workspace.compile_record("libn.so", "n", 6);
    let manifest_n = workspace.write_manifest(
        "n.toml",
        "n",
        "1.0.0",
        "general",
        "libn.so",
        "explicit",
        &[],
    );
    let mut failing = PluginRuntime::new();
    failing.load_manifest(&manifest_m).expect("load m");
    failing.load_manifest(&manifest_n).expect("load n");
    assert!(matches!(
        failing.activate_all(),
        Err(RuntimeError::MissingDependency { .. })
    ));
    assert!(!failing.plugin("m").expect("m").active);
    assert!(!failing.plugin("n").expect("n").active);
}

#[test]
fn deactivate_rejects_active_dependents_and_reports_failures() {
    let workspace = TestWorkspace::new("deactivate_errors");
    workspace.compile_record("liba.so", "a", 1);
    workspace.compile_record("libb.so", "b", 2);
    let manifest_a = workspace.write_manifest(
        "a.toml",
        "a",
        "1.0.0",
        "general",
        "liba.so",
        "explicit",
        &[],
    );
    let manifest_b = workspace.write_manifest(
        "b.toml",
        "b",
        "1.0.0",
        "general",
        "libb.so",
        "explicit",
        &["a"],
    );
    let mut runtime = PluginRuntime::new();
    runtime.load_manifest(&manifest_a).expect("load a");
    runtime.load_manifest(&manifest_b).expect("load b");
    runtime.activate("b").expect("activate b with a");
    match runtime.deactivate("a") {
        Err(RuntimeError::InvalidState { message }) => {
            assert!(message.contains("plugin a"));
            assert!(message.contains("plugin b"));
        }
        other => panic!("unexpected result: {other:?}"),
    }
    assert!(runtime.plugin("a").expect("a").active);
    runtime.deactivate("b").expect("deactivate b");
    runtime
        .deactivate("a")
        .expect("deactivate a after dependent");

    workspace.compile_record_with("libbad.so", "bad_deact", 8, &["-DRECORD_DEACTIVATE_ERROR"]);
    let manifest_bad = workspace.write_manifest(
        "bad.toml",
        "bad_deact",
        "1.0.0",
        "general",
        "libbad.so",
        "explicit",
        &[],
    );
    let mut failing = PluginRuntime::new();
    failing
        .load_manifest(&manifest_bad)
        .expect("load bad deact");
    failing.activate("bad_deact").expect("activate bad deact");
    match failing.deactivate("bad_deact") {
        Err(RuntimeError::DeactivationFailed { plugin, status }) => {
            assert_eq!(plugin, "bad_deact");
            assert_eq!(status, ManjaStatus::PLUGIN);
        }
        other => panic!("unexpected result: {other:?}"),
    }
    assert!(!failing.plugin("bad_deact").expect("plugin").active);
    assert_eq!(event_messages(&failing), vec!["activate-8", "deactivate-8"]);
    failing.activate("bad_deact").expect("reactivate");
    assert!(failing.plugin("bad_deact").expect("plugin").active);
}

#[test]
fn shutdown_deactivates_remaining_reports_first_error_and_is_idempotent() {
    let workspace = TestWorkspace::new("shutdown_errors");
    workspace.compile_record_with(
        "libfirst.so",
        "first_fail",
        1,
        &["-DRECORD_DEACTIVATE_ERROR"],
    );
    workspace.compile_record("libsecond.so", "second", 2);
    let manifest_first = workspace.write_manifest(
        "first.toml",
        "first_fail",
        "1.0.0",
        "general",
        "libfirst.so",
        "explicit",
        &[],
    );
    let manifest_second = workspace.write_manifest(
        "second.toml",
        "second",
        "1.0.0",
        "general",
        "libsecond.so",
        "explicit",
        &[],
    );
    let mut runtime = PluginRuntime::new();
    runtime.load_manifest(&manifest_first).expect("load first");
    runtime
        .load_manifest(&manifest_second)
        .expect("load second");
    runtime.activate("first_fail").expect("activate first");
    runtime.activate("second").expect("activate second");
    match runtime.shutdown() {
        Err(RuntimeError::DeactivationFailed { plugin, status }) => {
            assert_eq!(plugin, "first_fail");
            assert_eq!(status, ManjaStatus::PLUGIN);
        }
        other => panic!("unexpected result: {other:?}"),
    }
    assert!(!runtime.plugin("first_fail").expect("first").active);
    assert!(!runtime.plugin("second").expect("second").active);
    assert_eq!(
        event_messages(&runtime),
        vec!["activate-1", "activate-2", "deactivate-2", "deactivate-1",]
    );
    runtime.shutdown().expect("second shutdown is idempotent");
    assert!(matches!(
        runtime.load_manifest(&manifest_second),
        Err(RuntimeError::InvalidState { .. })
    ));
    assert!(matches!(
        runtime.load_plugins_dir(&workspace.dir),
        Err(RuntimeError::InvalidState { .. })
    ));
    assert!(matches!(
        runtime.activate("second"),
        Err(RuntimeError::InvalidState { .. })
    ));
}

#[test]
fn shutdown_clears_registrations_and_blocks_operations_until_drop() {
    let workspace = TestWorkspace::new("shutdown_registrations");
    workspace.compile_c("syntax.c", "libfake_syntax.so", &[]);
    let manifest = workspace.write_manifest(
        "syntax.toml",
        "fake_syntax",
        "1.0.0",
        "mixed",
        "libfake_syntax.so",
        "eager",
        &[],
    );
    let mut runtime = PluginRuntime::new();
    let documents = Arc::new(TestDocumentService::new());
    documents.insert(1, 1, b"hello".to_vec());
    register_document_plugin(&mut runtime, "doc.host", documents);
    runtime
        .activate("doc.host")
        .expect("activate document service plugin");
    runtime.load_manifest(&manifest).expect("load syntax");
    runtime.activate_eager().expect("activate eager");
    let service = runtime.service::<SyntaxService>().expect("service");
    let language_service = runtime
        .service::<LanguageService>()
        .expect("language service");
    let descriptor = language_descriptor(&language_service);
    let session = syntax_create_session(&service, descriptor, 1, 1).expect("session");
    runtime.shutdown().expect("shutdown");
    assert!(runtime.services::<LanguageService>().is_empty());
    assert!(runtime.service::<SyntaxService>().is_none());
    assert!(!service.is_available());
    assert!(matches!(
        syntax_destroy_session(&service, session),
        Err(RuntimeError::InvalidState { .. })
    ));
    assert!(matches!(
        runtime.require_service::<SyntaxService>(),
        Err(RuntimeError::InvalidState { .. })
    ));
    assert!(matches!(
        runtime.activate_eager(),
        Err(RuntimeError::InvalidState { .. })
    ));
    assert!(matches!(
        runtime.activate_all(),
        Err(RuntimeError::InvalidState { .. })
    ));
    runtime
        .deactivate("fake_syntax")
        .expect("inactive deactivate");
    assert!(runtime.discover_manifest(&manifest).is_ok());

    let mut dropped_runtime = PluginRuntime::new();
    dropped_runtime
        .load_manifest(&manifest)
        .expect("load for drop");
    dropped_runtime
        .activate("fake_syntax")
        .expect("activate for drop");
    let dropped_service = dropped_runtime
        .require_service::<SyntaxService>()
        .expect("service");
    let dropped_language = dropped_runtime
        .require_service::<LanguageService>()
        .expect("language service");
    let dropped_descriptor = language_descriptor(&dropped_language);
    assert!(dropped_service.is_available());
    drop(dropped_runtime);
    assert!(!dropped_service.is_available());
    assert!(matches!(
        syntax_create_session(&dropped_service, dropped_descriptor, 1, 1),
        Err(RuntimeError::InvalidState { .. })
    ));
}

#[test]
fn default_runtime_matches_new() {
    let runtime = PluginRuntime::default();
    assert!(runtime.plugins().is_empty());
    assert!(runtime.services::<LanguageService>().is_empty());
    assert!(runtime.service::<SyntaxService>().is_none());
    assert!(runtime.logs().is_empty());
}

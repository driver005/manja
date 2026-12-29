use std::fs;
use std::sync::Arc;

use abi::{LanguageService, ManjaLanguageDescriptorV1, ManjaStatus, SyntaxService};
use runtime::{PluginKind, PluginRuntime, RuntimeError};

use support::{
    TestDocumentService, TestWorkspace, event_messages, language_descriptor, language_info,
    register_document_plugin, syntax_apply_edit, syntax_create_session, syntax_destroy_session,
    syntax_highlight, synthetic_language_descriptor,
};

mod support;

#[test]
fn descriptor_rejections_are_structured() {
    let workspace = TestWorkspace::new("descriptor_rejections");
    let abi_cases = [
        ("bad_size", "-DBAD_STRUCT_SIZE", "struct_size"),
        ("bad_major", "-DBAD_MAJOR", "abi_major"),
        ("bad_minor", "-DBAD_MINOR", "abi_minor"),
    ];
    for (name, flag, expected_subject) in abi_cases {
        let output = format!("lib{name}.so");
        workspace.compile_c("badabi.c", &output, &[flag]);
        let manifest = workspace.write_manifest(
            &format!("{name}.toml"),
            "bad_abi",
            "1.0.0",
            "general",
            &output,
            "explicit",
            &[],
        );
        let mut runtime = PluginRuntime::new();
        let error = runtime
            .load_manifest(&manifest)
            .expect_err("invalid ABI descriptor must fail");
        assert!(
            matches!(error, RuntimeError::AbiMismatch { ref subject, .. } if subject.contains(expected_subject)),
            "unexpected error: {error:?}"
        );
        assert!(runtime.plugins().is_empty());
    }

    let descriptor_cases = [
        ("bad_id_empty", "-DBAD_ID_EMPTY", "plugin_id"),
        ("bad_id_utf8", "-DBAD_ID_UTF8", "plugin_id"),
        ("bad_version", "-DBAD_VERSION", "version"),
        ("bad_no_activate", "-DBAD_NO_ACTIVATE", "activate"),
    ];
    for (name, flag, expected_field) in descriptor_cases {
        let output = format!("lib{name}.so");
        workspace.compile_c("badabi.c", &output, &[flag]);
        let manifest = workspace.write_manifest(
            &format!("{name}.toml"),
            "bad_abi",
            "1.0.0",
            "general",
            &output,
            "explicit",
            &[],
        );
        let mut runtime = PluginRuntime::new();
        let error = runtime
            .load_manifest(&manifest)
            .expect_err("invalid descriptor field must fail");
        assert!(
            matches!(error, RuntimeError::InvalidDescriptor { ref field, .. } if field == expected_field),
            "unexpected error: {error:?}"
        );
        assert!(runtime.plugins().is_empty());
    }

    workspace.compile_record("libdup.so", "dup", 9);
    let dup_manifest = workspace.write_manifest(
        "dup.toml",
        "dup",
        "1.0.0",
        "general",
        "libdup.so",
        "explicit",
        &[],
    );
    let mut runtime = PluginRuntime::new();
    runtime
        .load_manifest(&dup_manifest)
        .expect("load duplicate candidate");
    assert!(matches!(
        runtime.load_manifest(&dup_manifest),
        Err(RuntimeError::DuplicatePlugin { id }) if id == "dup"
    ));
    assert_eq!(runtime.plugins().len(), 1);
}

#[test]
fn probe_language_service_validation_and_duplicate_syntax_service() {
    let workspace = TestWorkspace::new("probe_plugin");
    workspace.compile_c("probe.c", "libprobe.so", &[]);
    let probe_manifest = workspace.write_manifest(
        "probe.toml",
        "probe_plugin",
        "1.0.0",
        "language",
        "libprobe.so",
        "explicit",
        &[],
    );
    let mut runtime = PluginRuntime::new();
    runtime
        .load_manifest(&probe_manifest)
        .expect("load probe plugin");
    runtime.activate("probe_plugin").expect("activate probe");
    let probe_log = runtime
        .logs()
        .into_iter()
        .find(|entry| entry.message.starts_with("probe-statuses:"))
        .expect("probe status log");
    let statuses: Vec<i32> = probe_log.message["probe-statuses:".len()..]
        .split(',')
        .map(|value| value.parse::<i32>().expect("probe status"))
        .collect();
    assert_eq!(
        statuses,
        vec![
            ManjaStatus::OK,
            ManjaStatus::OK,
            ManjaStatus::INVALID_ARGUMENT,
            ManjaStatus::INVALID_ARGUMENT,
            ManjaStatus::ABI_MISMATCH,
            ManjaStatus::ABI_MISMATCH,
            ManjaStatus::ABI_MISMATCH,
        ]
    );
    let probe_services = runtime.services::<LanguageService>();
    assert_eq!(probe_services.len(), 2);
    assert!(
        probe_services
            .iter()
            .all(|service| service.plugin_id() == "probe_plugin")
    );
    let probe_language = language_info(&probe_services[0]);
    assert_eq!(probe_language.id, "probe");
    assert_eq!(probe_language.display_name, "Probe");
    assert_eq!(probe_language.extensions, vec!["probe"]);
    // SAFETY: active language services return stable static descriptors.
    unsafe {
        let pointer = language_descriptor(&probe_services[0]);
        assert!(!pointer.is_null());
        assert_eq!(
            ManjaLanguageDescriptorV1::to_rust(pointer)
                .expect("validated descriptor")
                .id,
            "probe"
        );
    }

    workspace.compile_c("syntax.c", "libdup_service.so", &["-DDUPLICATE_SERVICE"]);
    let duplicate_manifest = workspace.write_manifest(
        "dup_service.toml",
        "dup_service",
        "1.0.0",
        "syntax",
        "libdup_service.so",
        "explicit",
        &[],
    );
    runtime
        .load_manifest(&duplicate_manifest)
        .expect("load duplicate service plugin");
    runtime
        .activate("dup_service")
        .expect("duplicate service rejected, activation continues");
    assert!(runtime.logs().iter().any(|entry| {
        entry.plugin_id.as_deref() == Some("dup_service")
            && entry.message == format!("duplicate service status {}", ManjaStatus::ALREADY_EXISTS)
    }));
    let service = runtime.service::<SyntaxService>().expect("syntax service");
    assert_eq!(service.plugin_id(), "dup_service");
    assert!(service.is_available());
    runtime.shutdown().expect("shutdown");
    assert!(!service.is_available());
    assert!(runtime.service::<SyntaxService>().is_none());
    let unknown = synthetic_language_descriptor("fake");
    assert!(matches!(
        syntax_create_session(&service, &unknown, 1, 1),
        Err(RuntimeError::InvalidState { .. })
    ));
}

#[test]
fn dynamic_c_plugin_registers_services_and_runs_from_workers() {
    let workspace = TestWorkspace::new("c_plugin");
    workspace.compile_c("cplugin.c", "libc_fixture.so", &[]);
    let manifest_path = workspace.write_manifest(
        "plugin.toml",
        "c_fixture",
        "1.0.0",
        "mixed",
        "libc_fixture.so",
        "eager",
        &[],
    );

    let mut runtime = PluginRuntime::new();
    let documents = Arc::new(TestDocumentService::new());
    documents.insert(42, 1, b"hello".to_vec());
    documents.insert(42, 2, b"hello world".to_vec());
    register_document_plugin(&mut runtime, "doc.host", documents);
    runtime
        .activate("doc.host")
        .expect("activate document service plugin");
    let manifest = runtime
        .discover_manifest(&manifest_path)
        .expect("manifest discovery");
    assert_eq!(manifest.id, "c_fixture");
    assert_eq!(manifest.entry, Some(workspace.dir.join("libc_fixture.so")));
    let id = runtime
        .load_manifest(&manifest_path)
        .expect("load C plugin");
    assert_eq!(id, "c_fixture");
    assert!(!runtime.plugin("c_fixture").expect("plugin").active);
    runtime.activate_eager().expect("activate eager C plugin");
    assert!(runtime.plugin("c_fixture").expect("plugin").active);

    let language_service = runtime
        .service::<LanguageService>()
        .expect("C language service");
    assert_eq!(language_service.plugin_id(), "c_fixture");
    let descriptor = language_descriptor(&language_service);
    let language = language_info(&language_service);
    assert_eq!(language.id, "c_fixture");
    assert_eq!(language.display_name, "C Fixture");
    assert_eq!(language.extensions, vec!["cfix"]);
    assert_eq!(language.filenames, vec!["CPluginFixture"]);
    assert_eq!(language.brackets[0].open, "(");
    assert_eq!(language.brackets[0].close, ")");
    assert_eq!(language.grammar_abi_version, 15);
    let service = runtime
        .service::<SyntaxService>()
        .expect("C syntax service");
    assert_eq!(service.plugin_id(), "c_fixture");
    assert!(service.is_available());

    let session = syntax_create_session(&service, descriptor, 42, 1).expect("C create session");
    assert_ne!(session, 0);
    let highlight = syntax_highlight(&service, session, 42, 1, 0, 5).expect("C highlight");
    assert_eq!(highlight.spans.len(), 1);
    assert_eq!(highlight.names, vec!["keyword.c"]);
    syntax_apply_edit(&service, session, 42, 2, 5, 5, 11).expect("C apply edit");
    let edited = syntax_highlight(&service, session, 42, 2, 0, 11).expect("C edited highlight");
    assert_eq!(edited.spans.len(), 1);
    assert_eq!(edited.names, vec!["keyword.c"]);
    syntax_destroy_session(&service, session).expect("C destroy session");

    let unknown = synthetic_language_descriptor("unknown");
    let bad_language = syntax_create_session(&service, &unknown, 42, 1)
        .expect_err("C plugin rejects unknown language");
    assert!(matches!(
        bad_language,
        RuntimeError::PluginStatus { status, .. } if status == ManjaStatus::NOT_FOUND
    ));

    let worker_service = service.clone();
    let descriptor_address = descriptor as usize;
    std::thread::scope(|scope| {
        for _ in 0..4 {
            let worker_service = worker_service.clone();
            scope.spawn(move || {
                for _ in 0..8 {
                    let primary = descriptor_address as *const ManjaLanguageDescriptorV1;
                    let session = syntax_create_session(&worker_service, primary, 42, 1)
                        .expect("worker create session");
                    let highlight = syntax_highlight(&worker_service, session, 42, 1, 0, 5)
                        .expect("worker highlight");
                    assert_eq!(highlight.spans.len(), 1);
                    assert_eq!(highlight.names, vec!["keyword.c"]);
                    syntax_apply_edit(&worker_service, session, 42, 2, 5, 5, 11)
                        .expect("worker apply edit");
                    let edited = syntax_highlight(&worker_service, session, 42, 2, 0, 11)
                        .expect("worker edited highlight");
                    assert_eq!(edited.spans.len(), 1);
                    syntax_destroy_session(&worker_service, session)
                        .expect("worker destroy session");
                }
            });
        }
    });

    let logs = runtime.logs();
    assert!(logs.iter().any(|entry| {
        entry.plugin_id.as_deref() == Some("c_fixture") && entry.message == "c fixture activate"
    }));
    runtime
        .deactivate("c_fixture")
        .expect("deactivate C plugin");
    assert!(runtime.services::<LanguageService>().is_empty());
    assert!(runtime.service::<LanguageService>().is_none());
    assert!(!language_service.is_available());
    assert!(runtime.service::<SyntaxService>().is_none());
    assert!(!service.is_available());
    assert!(runtime.logs().iter().any(|entry| {
        entry.plugin_id.as_deref() == Some("c_fixture") && entry.message == "c fixture deactivate"
    }));
    runtime.shutdown().expect("shutdown");
}

#[test]
fn dynamic_rust_cdylib_plugin_registers_language_and_reads_documents() {
    let workspace = TestWorkspace::new("rust_plugin");
    workspace.compile_rust_fixture("librust_fixture.so");
    let manifest_path = workspace.write_manifest(
        "plugin.toml",
        "rust_fixture",
        "1.0.0",
        "language",
        "librust_fixture.so",
        "explicit",
        &[],
    );

    let mut runtime = PluginRuntime::new();
    let documents = Arc::new(TestDocumentService::new());
    documents.insert(99, 4, b"hello".to_vec());
    register_document_plugin(&mut runtime, "doc.host", documents);
    runtime
        .activate("doc.host")
        .expect("activate document service plugin");
    runtime
        .load_manifest(&manifest_path)
        .expect("load Rust plugin");
    runtime
        .activate("rust_fixture")
        .expect("activate Rust plugin");

    let language_service = runtime
        .service::<LanguageService>()
        .expect("Rust language service");
    assert_eq!(language_service.plugin_id(), "rust_fixture");
    let language = language_info(&language_service);
    assert_eq!(language.id, "rust_fixture");
    assert_eq!(language.display_name, "Rust Fixture");
    assert_eq!(language.extensions, vec!["rfix"]);
    assert_eq!(language.filenames, vec!["RustFixtureFile"]);
    assert_eq!(language.highlights_query, "(identifier) @variable.rust");
    let logs = runtime.logs();
    assert!(logs.iter().any(|entry| {
        entry.plugin_id.as_deref() == Some("rust_fixture")
            && entry.message == "rust fixture activate"
    }));
    assert!(logs.iter().any(|entry| {
        entry.plugin_id.as_deref() == Some("rust_fixture")
            && entry.message == "rust fixture document read ok"
    }));
    runtime.shutdown().expect("shutdown");
}

#[test]
fn load_manifest_failures_and_duplicate_detection() {
    let workspace = TestWorkspace::new("load_manifest_failures");
    let mut runtime = PluginRuntime::new();

    let missing = workspace.dir.join("missing.toml");
    assert!(matches!(
        runtime.load_manifest(&missing),
        Err(RuntimeError::Manifest { ref path, .. }) if path == &missing
    ));
    let malformed = workspace.write_text("malformed.toml", "[plugin]\nid = \"x\"\n");
    assert!(matches!(
        runtime.load_manifest(&malformed),
        Err(RuntimeError::Manifest { .. })
    ));
    let missing_library = workspace.write_manifest(
        "missing_library.toml",
        "missing_library",
        "1.0.0",
        "general",
        "not_a_library.so",
        "explicit",
        &[],
    );
    assert!(matches!(
        runtime.load_manifest(&missing_library),
        Err(RuntimeError::LibraryLoad { ref path, .. }) if path.ends_with("not_a_library.so")
    ));
    workspace.compile_c("missing.c", "libmissing.so", &[]);
    let missing_symbol = workspace.write_manifest(
        "missing_symbol.toml",
        "missing_symbol",
        "1.0.0",
        "general",
        "libmissing.so",
        "explicit",
        &[],
    );
    assert!(matches!(
        runtime.load_manifest(&missing_symbol),
        Err(RuntimeError::MissingSymbol { symbol, .. })
            if symbol == "manja_plugin_descriptor_v1"
    ));

    workspace.compile_record("libunique.so", "unique", 12);
    let duplicate = workspace.write_manifest(
        "duplicate.toml",
        "unique",
        "1.0.0",
        "general",
        "libunique.so",
        "explicit",
        &[],
    );
    assert_eq!(
        runtime.load_manifest(&duplicate).expect("first load"),
        "unique"
    );
    fs::remove_file(workspace.dir.join("libunique.so")).expect("remove library");
    assert!(matches!(
        runtime.load_manifest(&duplicate),
        Err(RuntimeError::DuplicatePlugin { id }) if id == "unique"
    ));
    assert!(runtime.plugin("unique").is_some());
}

#[test]
fn dynamic_descriptor_rejections_missing_symbol_abi_size_and_mismatch() {
    let workspace = TestWorkspace::new("rejections");
    workspace.compile_c("missing.c", "libmissing.so", &[]);
    workspace.compile_c("badabi.c", "libbad_abi.so", &["-DBAD_MAJOR"]);
    workspace.compile_c("badabi.c", "libbad_size.so", &["-DBAD_STRUCT_SIZE"]);

    let mut runtime = PluginRuntime::new();
    let missing_manifest = workspace.write_manifest(
        "missing.toml",
        "missing",
        "1.0.0",
        "general",
        "libmissing.so",
        "explicit",
        &[],
    );
    assert!(matches!(
        runtime.load_manifest(&missing_manifest),
        Err(RuntimeError::MissingSymbol { symbol, .. })
            if symbol == "manja_plugin_descriptor_v1"
    ));

    let bad_abi_manifest = workspace.write_manifest(
        "bad_abi.toml",
        "bad_abi",
        "1.0.0",
        "general",
        "libbad_abi.so",
        "explicit",
        &[],
    );
    assert!(matches!(
        runtime.load_manifest(&bad_abi_manifest),
        Err(RuntimeError::AbiMismatch { subject, .. }) if subject.contains("abi_major")
    ));

    let bad_size_manifest = workspace.write_manifest(
        "bad_size.toml",
        "bad_abi",
        "1.0.0",
        "general",
        "libbad_size.so",
        "explicit",
        &[],
    );
    assert!(matches!(
        runtime.load_manifest(&bad_size_manifest),
        Err(RuntimeError::AbiMismatch { subject, .. }) if subject.contains("struct_size")
    ));
    assert!(runtime.plugins().is_empty());
}

#[test]
fn dynamic_manifest_descriptor_mismatch_is_rejected() {
    let workspace = TestWorkspace::new("mismatch");
    workspace.compile_c("cplugin.c", "libc_fixture.so", &[]);
    let id_manifest = workspace.write_manifest(
        "id.toml",
        "different_id",
        "1.0.0",
        "mixed",
        "libc_fixture.so",
        "explicit",
        &[],
    );
    let mut runtime = PluginRuntime::new();
    assert!(matches!(
        runtime.load_manifest(&id_manifest),
        Err(RuntimeError::ManifestMismatch { field, .. }) if field == "id"
    ));
    assert!(runtime.plugins().is_empty());

    let version_manifest = workspace.write_manifest(
        "version.toml",
        "c_fixture",
        "2.0.0",
        "mixed",
        "libc_fixture.so",
        "explicit",
        &[],
    );
    assert!(matches!(
        runtime.load_manifest(&version_manifest),
        Err(RuntimeError::ManifestMismatch { field, .. }) if field == "version"
    ));
    assert!(runtime.plugins().is_empty());
}

#[test]
fn discover_manifest_reports_errors_without_registering_plugins() {
    let workspace = TestWorkspace::new("discover");
    workspace.compile_record("librecord.so", "record", 1);
    let manifest = workspace.write_manifest(
        "plugin.toml",
        "record",
        "1.0.0",
        "general",
        "librecord.so",
        "explicit",
        &[],
    );
    let runtime = PluginRuntime::new();
    let discovered = runtime
        .discover_manifest(&manifest)
        .expect("discover manifest");
    assert_eq!(discovered.id, "record");
    assert_eq!(discovered.kind, PluginKind::General);
    assert!(runtime.plugins().is_empty());

    let missing = workspace.dir.join("missing.toml");
    assert!(matches!(
        runtime.discover_manifest(&missing),
        Err(RuntimeError::Manifest { .. })
    ));
    let invalid = workspace.write_text("invalid.toml", "[plugin]\nid = \"x\"\n");
    assert!(matches!(
        runtime.discover_manifest(&invalid),
        Err(RuntimeError::Manifest { .. })
    ));
    let incompatible = workspace.write_text(
        "incompatible.toml",
        "[plugin]\nid = \"x\"\nversion = \"1.0.0\"\napi_version = \"2.0\"\nkind = \"general\"\nentry = \"x.so\"\n",
    );
    assert!(matches!(
        runtime.discover_manifest(&incompatible),
        Err(RuntimeError::AbiMismatch { .. })
    ));
}

#[test]
fn load_plugins_dir_loads_sorted_manifests_without_activating() {
    let workspace = TestWorkspace::new("plugins_dir");
    workspace.compile_record("libalpha.so", "alpha", 1);
    workspace.compile_record("libmiddle.so", "middle", 2);
    workspace.compile_record("libzeta.so", "zeta", 3);
    workspace.compile_record("libnested.so", "nested", 4);
    let root = workspace.dir.join("plugins");
    workspace.write_manifest(
        "plugins/03_zeta/plugin.toml",
        "zeta",
        "1.0.0",
        "general",
        "../../libzeta.so",
        "eager",
        &[],
    );
    workspace.write_manifest(
        "plugins/01_alpha/plugin.toml",
        "alpha",
        "1.0.0",
        "general",
        "../../libalpha.so",
        "eager",
        &[],
    );
    workspace.write_manifest(
        "plugins/02_middle/plugin.toml",
        "middle",
        "1.0.0",
        "general",
        "../../libmiddle.so",
        "eager",
        &[],
    );
    workspace.write_manifest(
        "plugins/01_alpha/nested/plugin.toml",
        "nested",
        "1.0.0",
        "general",
        "../../../libnested.so",
        "eager",
        &[],
    );
    fs::create_dir_all(root.join("04_empty")).expect("empty plugin dir");
    fs::create_dir_all(root.join("05_stray/plugin.toml")).expect("plugin.toml directory");
    fs::write(root.join("05_stray/readme.txt"), "ignore").expect("stray file in plugin dir");
    fs::write(root.join("stray.txt"), "ignore").expect("stray file");

    let mut runtime = PluginRuntime::new();
    let loaded = runtime
        .load_plugins_dir(&root)
        .expect("load plugin directory");
    assert_eq!(loaded, 3);
    let ids: Vec<String> = runtime
        .plugins()
        .into_iter()
        .map(|plugin| plugin.id)
        .collect();
    assert_eq!(ids, vec!["alpha", "middle", "zeta"]);
    assert!(runtime.plugin("nested").is_none());
    assert!(runtime.plugins().iter().all(|plugin| !plugin.active));
    assert!(event_messages(&runtime).is_empty());

    runtime.activate_all().expect("activate all loaded plugins");
    assert!(runtime.plugins().iter().all(|plugin| plugin.active));
    assert_eq!(
        event_messages(&runtime),
        vec!["activate-1", "activate-2", "activate-3"]
    );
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
}

#[test]
fn load_plugins_dir_discovers_nested_language_groups() {
    let workspace = TestWorkspace::new("plugins_dir_nested");
    workspace.compile_record("libdeep.so", "deep", 1);
    workspace.write_manifest(
        "plugins/langs/nested/plugin.toml",
        "deep",
        "1.0.0",
        "general",
        "../../../libdeep.so",
        "explicit",
        &[],
    );
    let mut runtime = PluginRuntime::new();
    let loaded = runtime
        .load_plugins_dir(workspace.dir.join("plugins"))
        .expect("load nested plugin group");
    assert_eq!(loaded, 1);
    assert_eq!(
        runtime.plugin("deep").map(|plugin| plugin.id).as_deref(),
        Some("deep")
    );
}

#[test]
fn load_plugins_dir_validates_directory_arguments() {
    let workspace = TestWorkspace::new("plugins_dir_validation");
    let mut runtime = PluginRuntime::new();
    let missing = workspace.dir.join("missing");
    assert!(matches!(
        runtime.load_plugins_dir(&missing),
        Err(RuntimeError::InvalidArgument { .. })
    ));
    let file = workspace.dir.join("not_a_directory");
    fs::write(&file, "content").expect("write file");
    assert!(matches!(
        runtime.load_plugins_dir(&file),
        Err(RuntimeError::InvalidArgument { .. })
    ));
    let empty = workspace.dir.join("empty");
    fs::create_dir_all(&empty).expect("create empty dir");
    assert_eq!(runtime.load_plugins_dir(&empty).expect("empty dir"), 0);
    assert!(runtime.plugins().is_empty());
}

#[test]
fn load_plugins_dir_propagates_bad_manifest_and_load_errors_cleanly() {
    let workspace = TestWorkspace::new("plugins_dir_errors");
    let bad_manifest_root = workspace.dir.join("bad_manifests");
    let bad_manifest_dir = bad_manifest_root.join("a_bad");
    fs::create_dir_all(&bad_manifest_dir).expect("bad manifest dir");
    fs::write(
        bad_manifest_dir.join("plugin.toml"),
        "[plugin]\nid = \"bad\"\n",
    )
    .expect("write bad manifest");
    let mut runtime = PluginRuntime::new();
    let error = runtime
        .load_plugins_dir(&bad_manifest_root)
        .expect_err("invalid manifest must fail");
    assert!(matches!(
        error,
        RuntimeError::Manifest { ref path, .. }
            if path.ends_with("a_bad/plugin.toml")
    ));
    assert!(runtime.plugins().is_empty());

    let bad_load_root = workspace.dir.join("bad_load");
    let bad_load_dir = bad_load_root.join("a_missing");
    fs::create_dir_all(&bad_load_dir).expect("bad load dir");
    workspace.compile_c("missing.c", "bad_load/a_missing/libmissing.so", &[]);
    workspace.write_manifest(
        "bad_load/a_missing/plugin.toml",
        "missing",
        "1.0.0",
        "general",
        "libmissing.so",
        "explicit",
        &[],
    );
    let mut runtime = PluginRuntime::new();
    let error = runtime
        .load_plugins_dir(&bad_load_root)
        .expect_err("missing symbol must fail");
    assert!(matches!(
        error,
        RuntimeError::MissingSymbol { ref path, .. }
            if path.ends_with("bad_load/a_missing/libmissing.so")
    ));
    assert!(runtime.plugins().is_empty());

    let mismatch_root = workspace.dir.join("mismatch_dir");
    workspace.compile_record("libmismatch.so", "actual_id", 7);
    workspace.write_manifest(
        "mismatch_dir/a_mismatch/plugin.toml",
        "expected_id",
        "1.0.0",
        "general",
        "../../libmismatch.so",
        "explicit",
        &[],
    );
    let mut runtime = PluginRuntime::new();
    assert!(matches!(
        runtime.load_plugins_dir(&mismatch_root),
        Err(RuntimeError::ManifestMismatch { field, .. }) if field == "id"
    ));
    assert!(runtime.plugins().is_empty());
}

#[test]
fn load_plugins_dir_reports_duplicate_plugin_ids() {
    let workspace = TestWorkspace::new("plugins_dir_duplicate");
    workspace.compile_record("libdup.so", "dup", 1);
    let root = workspace.dir.join("plugins");
    workspace.write_manifest(
        "plugins/a/plugin.toml",
        "dup",
        "1.0.0",
        "general",
        "../../libdup.so",
        "explicit",
        &[],
    );
    workspace.write_manifest(
        "plugins/b/plugin.toml",
        "dup",
        "1.0.0",
        "general",
        "../../libdup.so",
        "explicit",
        &[],
    );
    let mut runtime = PluginRuntime::new();
    assert!(matches!(
        runtime.load_plugins_dir(&root),
        Err(RuntimeError::DuplicatePlugin { id }) if id == "dup"
    ));
    assert_eq!(runtime.plugins().len(), 1);
}

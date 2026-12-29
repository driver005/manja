use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicI32, AtomicU64, Ordering};

use abi::{ManjaStatus, PluginAbi};
use runtime::{
    ActivationPolicy, DocumentError, DocumentProvider, GrammarAbi, HighlightBatch,
    InMemoryDocumentProvider, PluginKind, PluginManifest, PluginRuntime, RuntimeError, SyntaxEdit,
};

struct TestWorkspace {
    dir: PathBuf,
}

impl TestWorkspace {
    fn new(name: &str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let stem = Path::new(env!("CARGO_MANIFEST_DIR"));
        let dir = stem.join("../../target/runtime-tests").join(format!(
            "{}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
            name
        ));
        fs::create_dir_all(&dir).expect("create test workspace");
        Self { dir }
    }

    fn fixtures_dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures")
    }

    fn workspace_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn compile_c(&self, source: &str, output: &str, extra: &[&str]) -> PathBuf {
        let source_path = Self::fixtures_dir().join(source);
        let output_path = self.dir.join(output);
        let include_path = Self::workspace_root().join("include");
        let compiler = std::env::var("CC").unwrap_or_else(|_| "cc".to_owned());
        let mut command = Command::new(compiler);
        command
            .arg("-shared")
            .arg("-fPIC")
            .arg("-O2")
            .arg("-std=c11")
            .arg("-I")
            .arg(include_path);
        command.args(extra);
        command.arg(source_path).arg("-o").arg(&output_path);
        let result = command.output().expect("run C compiler");
        assert!(
            result.status.success(),
            "C compilation failed: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        output_path
    }

    fn compile_rust_fixture(&self, output: &str) -> PathBuf {
        let source = Self::fixtures_dir().join("plugin.rs");
        let output_path = self.dir.join(output);
        let compiler = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_owned());
        let result = Command::new(compiler)
            .args(["--edition", "2024", "--crate-type", "cdylib", "-O", "-o"])
            .arg(&output_path)
            .arg(source)
            .output()
            .expect("run rustc");
        assert!(
            result.status.success(),
            "Rust fixture compilation failed: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        output_path
    }

    fn compile_record(&self, output: &str, id: &str, number: u8) -> PathBuf {
        let number_flag = format!("-DRECORD_N={number}");
        let id_flag = format!("-DPLUGIN_ID=\"{id}\"");
        self.compile_c("record.c", output, &[&number_flag, &id_flag])
    }

    #[allow(clippy::too_many_arguments)]
    fn write_manifest(
        &self,
        name: &str,
        id: &str,
        version: &str,
        kind: &str,
        entry: &str,
        activation: &str,
        dependencies: &[&str],
    ) -> PathBuf {
        let deps = dependencies
            .iter()
            .map(|dependency| format!("\"{dependency}\""))
            .collect::<Vec<_>>()
            .join(", ");
        let text = format!(
            "[plugin]\nid = \"{id}\"\nversion = \"{version}\"\napi_version = \"1.0\"\nkind = \"{kind}\"\nentry = \"{entry}\"\nactivation = \"{activation}\"\ndependencies = [{deps}]\nextensions = [\"fixture\"]\n"
        );
        let path = self.dir.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create manifest directory");
        }
        fs::write(&path, text).expect("write manifest");
        path
    }
}

impl Drop for TestWorkspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn event_messages(runtime: &PluginRuntime) -> Vec<String> {
    runtime
        .logs()
        .into_iter()
        .filter(|entry| {
            entry.message.starts_with("activate-") || entry.message.starts_with("deactivate-")
        })
        .map(|entry| entry.message)
        .collect()
}
#[test]
fn manifest_parsing_and_api_compatibility_without_loading_code() {
    let workspace = TestWorkspace::new("manifest");
    let manifest_path = workspace.dir.join("plugin.toml");
    let manifest_text = r#"
# comment
[plugin]
id = "demo.plugin"
version = "1.2.3"
api_version = "1.0"
kind = "mixed"
entry = "libdemo.so"
activation = "lazy"
dependencies = [
  "dep_one",
  "dep_two",
]
extensions = ["demo", "dm"]
"#;
    fs::write(&manifest_path, manifest_text).expect("write manifest");
    let manifest = PluginManifest::from_file(&manifest_path).expect("parse manifest");
    assert_eq!(manifest.id, "demo.plugin");
    assert_eq!(manifest.version, "1.2.3");
    assert_eq!(manifest.api_version, "1.0");
    assert_eq!(manifest.kind, PluginKind::Mixed);
    assert_eq!(manifest.activation, ActivationPolicy::Lazy);
    assert_eq!(manifest.dependencies, vec!["dep_one", "dep_two"]);
    assert_eq!(manifest.extensions, vec!["demo", "dm"]);
    assert_eq!(manifest.entry, Some(workspace.dir.join("libdemo.so")));

    let mut runtime = PluginRuntime::new();
    let discovered = runtime
        .discover_manifest(&manifest_path)
        .expect("discover does not load library");
    assert_eq!(discovered.id, "demo.plugin");
    assert!(runtime.plugins().is_empty());
    assert!(matches!(
        runtime.load_manifest(&manifest_path),
        Err(RuntimeError::LibraryLoad { .. })
    ));

    let incompatible = workspace.dir.join("incompatible.toml");
    fs::write(
        &incompatible,
        manifest_text.replace("api_version = \"1.0\"", "api_version = \"2.0\""),
    )
    .expect("write incompatible");
    assert!(matches!(
        PluginManifest::from_file(&incompatible),
        Err(RuntimeError::AbiMismatch { .. })
    ));
    fs::write(
        &incompatible,
        manifest_text.replace("api_version = \"1.0\"", "api_version = \"1.1\""),
    )
    .expect("write incompatible minor");
    assert!(matches!(
        PluginManifest::from_file(&incompatible),
        Err(RuntimeError::AbiMismatch { .. })
    ));

    assert!(matches!(
        PluginManifest::parse_str("[plugin]\nid = \"x\"\n", None),
        Err(RuntimeError::Manifest { .. })
    ));
    assert!(matches!(
        PluginManifest::parse_str(
            "[plugin]\nid = \"x\"\nversion = \"1.0.0\"\napi_version = \"1.0\"\nkind = \"general\"\nentry = \"a.so\"\nunknown = \"x\"\n",
            None
        ),
        Err(RuntimeError::Manifest { .. })
    ));
    let absolute = workspace.dir.join("absolute.so");
    let absolute_text = format!(
        "[plugin]\nid = \"abs\"\nversion = \"1.0.0\"\napi_version = \"1.0\"\nkind = \"syntax\"\nentry = \"{}\"\n",
        absolute.display()
    );
    let parsed = PluginManifest::parse_str(&absolute_text, None).expect("absolute entry");
    assert_eq!(parsed.entry, Some(absolute));
}

#[test]
fn language_registration_activation_copy_and_lookup() {
    let workspace = TestWorkspace::new("language_plugin");
    workspace.compile_c("language.c", "liblanguage.so", &[]);
    let manifest_path = workspace.write_manifest(
        "plugin.toml",
        "lang_plugin",
        "1.0.0",
        "general",
        "liblanguage.so",
        "explicit",
        &[],
    );
    let mut runtime = PluginRuntime::new();
    let loaded = runtime
        .load_manifest(&manifest_path)
        .expect("load language plugin");
    assert_eq!(loaded, "lang_plugin");
    assert!(!runtime.plugin("lang_plugin").expect("plugin").active);
    assert!(runtime.languages().is_empty());

    runtime.activate("lang_plugin").expect("activate");
    let plugin = runtime.plugin("lang_plugin").expect("plugin");
    assert!(plugin.active);
    assert_eq!(plugin.kind, PluginKind::General);

    let alpha = runtime.find_language("alpha").expect("alpha language");
    assert_eq!(alpha.id, "alpha");
    assert_eq!(alpha.display_name, "Alpha Language");
    assert_eq!(alpha.extensions, vec!["alp", "alpha"]);
    assert_eq!(alpha.filenames, vec!["AlphaFile"]);
    assert_eq!(alpha.line_comment, "#");
    assert_eq!(alpha.block_comment_start, "<!--");
    assert_eq!(alpha.block_comment_end, "-->");
    assert_eq!(
        alpha.brackets,
        vec![runtime::BracketPairInfo {
            open: "<!--".to_owned(),
            close: "-->".to_owned()
        }]
    );
    assert_eq!(alpha.highlights_query, "(identifier) @variable");
    assert_eq!(alpha.grammar_abi_version, 14);
    assert!(GrammarAbi::supports(13));
    assert!(GrammarAbi::supports(14));
    assert!(GrammarAbi::supports(15));
    assert!(!GrammarAbi::supports(12));
    assert!(!GrammarAbi::supports(16));

    let beta = runtime.find_language_by_id("beta").expect("beta language");
    assert_eq!(beta.extensions, vec!["bet"]);
    assert_eq!(runtime.languages().len(), 2);

    assert_eq!(
        runtime
            .find_language_by_extension("alp")
            .expect("extension lookup")
            .id,
        "alpha"
    );
    assert_eq!(
        runtime
            .find_language_by_extension(".ALPHA")
            .expect("case-insensitive extension lookup")
            .id,
        "alpha"
    );
    assert_eq!(
        runtime
            .find_language_by_path("/tmp/project/AlphaFile")
            .expect("filename lookup")
            .id,
        "alpha"
    );
    assert_eq!(
        runtime
            .find_language_by_path("/tmp/project/main.BET")
            .expect("path extension lookup")
            .id,
        "beta"
    );
    assert!(
        runtime
            .find_language_by_path("/tmp/project/unknown.xyz")
            .is_none()
    );
    assert!(runtime.find_language("missing").is_none());

    let logs = runtime.logs();
    assert!(logs.iter().any(|entry| {
        entry.plugin_id.as_deref() == Some("lang_plugin")
            && entry.level == 2
            && entry.message == "language plugin active"
    }));

    runtime.deactivate("lang_plugin").expect("deactivate");
    assert!(!runtime.plugin("lang_plugin").expect("plugin").active);
    assert!(runtime.languages().is_empty());
    runtime.shutdown().expect("shutdown");
    assert!(runtime.languages().is_empty());
    assert!(runtime.syntax_service().is_none());
}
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
fn duplicate_language_service_and_language_descriptor_validation() {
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
            ManjaStatus::ALREADY_EXISTS,
            ManjaStatus::ABI_MISMATCH,
            ManjaStatus::INVALID_ARGUMENT,
            ManjaStatus::ABI_MISMATCH,
            ManjaStatus::ABI_MISMATCH,
            ManjaStatus::INVALID_ARGUMENT,
            ManjaStatus::INVALID_ARGUMENT,
        ]
    );
    assert_eq!(
        runtime.find_language("probe").expect("probe language").id,
        "probe"
    );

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
    let service = runtime.syntax_service().expect("syntax service");
    assert_eq!(service.plugin_id(), "dup_service");
    assert!(service.is_available());
    runtime.shutdown().expect("shutdown");
    assert!(!service.is_available());
    assert!(runtime.syntax_service().is_none());
    assert!(matches!(
        service.create_session("fake", 1, 1),
        Err(RuntimeError::InvalidState { .. })
    ));
}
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
    assert!(runtime.find_language("orphan").is_none());
    assert!(runtime.languages().is_empty());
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
}
#[test]
fn document_provider_bounds_and_in_memory_semantics() {
    let provider = InMemoryDocumentProvider::new();
    provider.insert(1, 1, b"abcdef".to_vec());
    assert_eq!(provider.length(1, 1).expect("length"), 6);
    let mut buffer = [0_u8; 4];
    assert_eq!(provider.read(1, 1, 0, &mut buffer).expect("read"), 4);
    assert_eq!(&buffer, b"abcd");
    let mut buffer = [0_u8; 4];
    assert_eq!(provider.read(1, 1, 4, &mut buffer).expect("tail read"), 2);
    assert_eq!(&buffer[..2], b"ef");
    assert_eq!(provider.read(1, 1, 6, &mut buffer).expect("eof read"), 0);
    assert_eq!(
        provider.read(1, 1, 7, &mut buffer),
        Err(DocumentError::InvalidRange)
    );
    assert_eq!(provider.length(2, 1), Err(DocumentError::DocumentNotFound));
    assert_eq!(provider.length(1, 9), Err(DocumentError::VersionNotFound));
    assert_eq!(
        provider.read(1, 9, 0, &mut buffer),
        Err(DocumentError::VersionNotFound)
    );
    assert_eq!(
        DocumentError::VersionNotFound.status(),
        ManjaStatus::NOT_FOUND
    );
    assert_eq!(
        DocumentError::InvalidRange.status(),
        ManjaStatus::INVALID_ARGUMENT
    );

    provider.insert(1, 2, b"new".to_vec());
    assert_eq!(provider.length(1, 2).expect("version 2"), 3);
    assert_eq!(provider.length(1, 1).expect("version 1 kept"), 6);
    provider.remove_version(1, 1);
    assert_eq!(provider.length(1, 1), Err(DocumentError::VersionNotFound));
    provider.remove_document(1);
    assert_eq!(provider.length(1, 2), Err(DocumentError::DocumentNotFound));
}

#[test]
fn fake_syntax_plugin_safe_wrapper_and_document_errors() {
    let workspace = TestWorkspace::new("fake_syntax");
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
    let mut session = service
        .create_session("fake", 7, 1)
        .expect("create session");
    let batch = session.highlight(1, 0..5).expect("initial highlight");
    assert_eq!(batch.spans.len(), 1);
    assert_eq!(batch.spans[0].start_byte, 0);
    assert_eq!(batch.spans[0].end_byte, 1);
    assert_eq!(batch.name_for(&batch.spans[0]), Some("keyword"));

    session
        .apply_edit(SyntaxEdit::new(2, 5, 5, 11))
        .expect("apply edit");
    let batch = session.highlight(2, 0..17).expect("post-edit highlight");
    assert_eq!(batch.spans.len(), 1);
    assert_eq!(batch.name_for(&batch.spans[0]), Some("keyword"));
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
    drop(session);
    runtime.shutdown().expect("shutdown");
}
#[test]
fn custom_document_provider_is_used_from_callbacks() {
    let workspace = TestWorkspace::new("custom_provider");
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
    runtime
        .register_document(42, 1, b"hello".to_vec())
        .expect("register version 1");
    runtime
        .register_document(42, 2, b"hello world".to_vec())
        .expect("register version 2");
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

    let language = runtime.find_language("c_fixture").expect("C language");
    assert_eq!(language.display_name, "C Fixture");
    assert_eq!(language.extensions, vec!["cfix"]);
    assert_eq!(language.filenames, vec!["CPluginFixture"]);
    assert_eq!(language.brackets[0].open, "(");
    assert_eq!(language.brackets[0].close, ")");
    assert_eq!(language.grammar_abi_version, 15);
    let service = runtime.syntax_service().expect("C syntax service");
    assert_eq!(service.plugin_id(), "c_fixture");
    assert!(service.is_available());

    let mut session = service
        .create_session("c_fixture", 42, 1)
        .expect("C create session");
    assert_eq!(session.document(), 42);
    let batch = session.highlight(1, 0..5).expect("C highlight");
    assert_eq!(batch.spans.len(), 1);
    assert_eq!(batch.names, vec!["keyword.c"]);
    assert_eq!(batch.name_for(&batch.spans[0]), Some("keyword.c"));
    session
        .apply_edit(SyntaxEdit::new(2, 5, 5, 11))
        .expect("C apply edit");
    let edited = session.highlight(2, 0..11).expect("C edited highlight");
    assert_eq!(edited.name_for(&edited.spans[0]), Some("keyword.c"));
    drop(session);

    let bad_language = service
        .create_session("unknown", 42, 1)
        .expect_err("C plugin rejects unknown language");
    assert!(matches!(
        bad_language,
        RuntimeError::PluginStatus { status, .. } if status == ManjaStatus::NOT_FOUND
    ));

    let worker_service = service.clone();
    std::thread::scope(|scope| {
        for _ in 0..4 {
            let worker_service = worker_service.clone();
            scope.spawn(move || {
                for _ in 0..8 {
                    let mut session = worker_service
                        .create_session("c_fixture", 42, 1)
                        .expect("worker create session");
                    let batch = session.highlight(1, 0..5).expect("worker highlight");
                    assert_eq!(batch.spans.len(), 1);
                    session
                        .apply_edit(SyntaxEdit::new(2, 5, 5, 11))
                        .expect("worker apply edit");
                    let edited = session
                        .highlight(2, 0..11)
                        .expect("worker edited highlight");
                    assert_eq!(edited.spans.len(), 1);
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
    assert!(runtime.find_language("c_fixture").is_none());
    assert!(runtime.syntax_service().is_none());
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
    runtime
        .register_document(99, 4, b"hello".to_vec())
        .expect("register document");
    runtime
        .load_manifest(&manifest_path)
        .expect("load Rust plugin");
    runtime
        .activate("rust_fixture")
        .expect("activate Rust plugin");

    let language = runtime
        .find_language_by_id("rust_fixture")
        .expect("Rust plugin language");
    assert_eq!(language.display_name, "Rust Fixture");
    assert_eq!(language.extensions, vec!["rfix"]);
    assert_eq!(language.filenames, vec!["RustFixtureFile"]);
    assert_eq!(language.highlights_query, "(identifier) @variable.rust");
    assert_eq!(
        runtime
            .find_language_by_path("notes.rfix")
            .expect("path lookup")
            .id,
        "rust_fixture"
    );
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
    let manifest_path = workspace.write_manifest(
        "plugin.toml",
        "different_id",
        "1.0.0",
        "mixed",
        "libc_fixture.so",
        "explicit",
        &[],
    );
    let mut runtime = PluginRuntime::new();
    assert!(matches!(
        runtime.load_manifest(&manifest_path),
        Err(RuntimeError::ManifestMismatch { field, .. }) if field == "id"
    ));
    assert!(runtime.plugins().is_empty());
}

#[test]
fn load_plugins_dir_loads_sorted_immediate_manifests_without_activating() {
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
fn highlight_batch_helpers_and_grammar_support() {
    let batch = HighlightBatch {
        spans: vec![runtime::HighlightSpan {
            start_byte: 1,
            end_byte: 4,
            highlight_id: 0,
            flags: 0,
        }],
        names: vec!["function".to_owned()],
    };
    assert_eq!(batch.name_for(&batch.spans[0]), Some("function"));
    let empty = HighlightBatch::default();
    assert!(empty.spans.is_empty());
    assert!(GrammarAbi::supports(PluginAbi::GRAMMAR_ABI_VERSION));
}

use provider::CountingProvider;

mod provider {
    use super::*;

    pub(super) struct CountingProvider {
        pub(super) inner: InMemoryDocumentProvider,
        pub(super) length_calls: AtomicI32,
        pub(super) read_calls: AtomicI32,
    }

    impl CountingProvider {
        pub(super) fn new() -> Self {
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
}

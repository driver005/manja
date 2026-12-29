use std::ffi::{c_char, c_void};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr;
use std::sync::atomic::{AtomicI32, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};

use abi::{
    ManjaBracketPairV1, ManjaEditDeltaV1, ManjaHighlightSinkV1, ManjaHighlightSpanV1,
    ManjaHostApiV1, ManjaLanguageDescriptorV1, ManjaPluginDescriptorV1, ManjaStatus, ManjaString,
    ManjaSyntaxServiceV1, ManjaSyntaxSession, PluginAbi,
};
use runtime::{
    ActivationPolicy, DocumentError, DocumentProvider, GrammarAbi, HighlightBatch,
    InMemoryDocumentProvider, PluginKind, PluginManifest, PluginRuntime, RuntimeError, SyntaxEdit,
};

static GRAMMAR_MARKER: u8 = 15;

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
        let source = Self::fixtures_dir().join("rust_plugin.rs");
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
        fs::write(&path, text).expect("write manifest");
        path
    }
}

impl Drop for TestWorkspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

static DUPLICATE_SERVICE_STATUS: AtomicI32 = AtomicI32::new(0);

static PROBE_STATUSES: LazyLock<Mutex<Vec<i32>>> = LazyLock::new(|| Mutex::new(Vec::new()));

static ORDER_EVENTS: LazyLock<Mutex<Vec<String>>> = LazyLock::new(|| Mutex::new(Vec::new()));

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
fn builtin_registration_activation_language_copy_and_lookup() {
    let mut runtime = PluginRuntime::new();
    let descriptor = TestPlugins::descriptor(
        "lang_plugin",
        "1.0.0",
        Some(LanguagePlugin::activate),
        Some(LanguagePlugin::deactivate),
    );
    runtime
        .register_builtin(descriptor)
        .expect("register builtin");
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
    let mut runtime = PluginRuntime::new();
    let activate =
        Some(RecordingPlugin::<9>::activate as unsafe extern "C" fn(*const ManjaHostApiV1) -> i32);

    let mut wrong_size = TestPlugins::descriptor("bad_size", "1.0.0", activate, None);
    wrong_size.struct_size -= 4;
    assert!(matches!(
        runtime.register_builtin(wrong_size),
        Err(RuntimeError::AbiMismatch { subject, .. }) if subject.contains("struct_size")
    ));

    let mut wrong_major = TestPlugins::descriptor("bad_major", "1.0.0", activate, None);
    wrong_major.abi_major = 2;
    assert!(matches!(
        runtime.register_builtin(wrong_major),
        Err(RuntimeError::AbiMismatch { subject, .. }) if subject.contains("abi_major")
    ));

    let mut wrong_minor = TestPlugins::descriptor("bad_minor", "1.0.0", activate, None);
    wrong_minor.abi_minor = 1;
    assert!(matches!(
        runtime.register_builtin(wrong_minor),
        Err(RuntimeError::AbiMismatch { subject, .. }) if subject.contains("abi_minor")
    ));

    let mut empty_id = TestPlugins::descriptor("bad", "1.0.0", activate, None);
    empty_id.plugin_id = ManjaString::empty();
    assert!(matches!(
        runtime.register_builtin(empty_id),
        Err(RuntimeError::InvalidDescriptor { field, .. }) if field == "plugin_id"
    ));

    let mut invalid_utf8 = TestPlugins::descriptor("bad", "1.0.0", activate, None);
    invalid_utf8.plugin_id = ManjaString::from_bytes(&[0xff, 0xfe]);
    assert!(matches!(
        runtime.register_builtin(invalid_utf8),
        Err(RuntimeError::InvalidDescriptor { field, .. }) if field == "plugin_id"
    ));

    let invalid_version = TestPlugins::descriptor("bad_version", "1.0", activate, None);
    assert!(matches!(
        runtime.register_builtin(invalid_version),
        Err(RuntimeError::InvalidDescriptor { field, .. }) if field == "version"
    ));

    let missing_activate = TestPlugins::descriptor("no_activate", "1.0.0", None, None);
    assert!(matches!(
        runtime.register_builtin(missing_activate),
        Err(RuntimeError::InvalidDescriptor { field, .. }) if field == "activate"
    ));

    assert!(runtime.plugins().is_empty());
    let valid = TestPlugins::descriptor("dup", "1.0.0", activate, None);
    runtime.register_builtin(valid).expect("register dup");
    assert!(matches!(
        runtime.register_builtin(valid),
        Err(RuntimeError::DuplicatePlugin { id }) if id == "dup"
    ));

    let manifest = PluginManifest::for_builtin(
        "mismatch",
        "1.0.0",
        PluginKind::General,
        ActivationPolicy::Explicit,
        Vec::new(),
        Vec::new(),
    )
    .expect("manifest");
    let mismatched_descriptor = TestPlugins::descriptor("other", "1.0.0", activate, None);
    assert!(matches!(
        runtime.register_builtin_with_manifest(manifest, mismatched_descriptor),
        Err(RuntimeError::ManifestMismatch { field, .. }) if field == "id"
    ));
}

#[test]
fn duplicate_language_service_and_language_descriptor_validation() {
    let mut runtime = PluginRuntime::new();
    let probe = TestPlugins::descriptor(
        "probe_plugin",
        "1.0.0",
        Some(ProbePlugin::activate),
        Some(ProbePlugin::deactivate),
    );
    runtime
        .register_builtin(probe)
        .expect("register probe plugin");
    runtime.activate("probe_plugin").expect("activate probe");
    let statuses = PROBE_STATUSES.lock().expect("probe statuses").clone();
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

    let duplicate_service = TestPlugins::descriptor(
        "dup_service",
        "1.0.0",
        Some(DuplicateServicePlugin::activate),
        Some(DuplicateServicePlugin::deactivate),
    );
    runtime
        .register_builtin(duplicate_service)
        .expect("register duplicate service plugin");
    runtime
        .activate("dup_service")
        .expect("duplicate service rejected, activation continues");
    assert_eq!(
        DUPLICATE_SERVICE_STATUS.load(Ordering::SeqCst),
        ManjaStatus::ALREADY_EXISTS
    );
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
    let mut runtime = PluginRuntime::new();
    let descriptor = TestPlugins::descriptor(
        "fail_plugin",
        "1.0.0",
        Some(FailingPlugin::activate),
        Some(FailingPlugin::deactivate),
    );
    runtime
        .register_builtin(descriptor)
        .expect("register failing plugin");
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
    let mut runtime = PluginRuntime::new();
    let deps_a: [&str; 0] = [];
    BuiltinFixture::register_order_plugin(
        &mut runtime,
        "a",
        ActivationPolicy::Eager,
        &deps_a,
        TestPlugins::descriptor(
            "a",
            "1.0.0",
            Some(RecordingPlugin::<1>::activate),
            Some(RecordingPlugin::<1>::deactivate),
        ),
    );
    BuiltinFixture::register_order_plugin(
        &mut runtime,
        "b",
        ActivationPolicy::Eager,
        &["a"],
        TestPlugins::descriptor(
            "b",
            "1.0.0",
            Some(RecordingPlugin::<2>::activate),
            Some(RecordingPlugin::<2>::deactivate),
        ),
    );
    BuiltinFixture::register_order_plugin(
        &mut runtime,
        "c",
        ActivationPolicy::Eager,
        &["b"],
        TestPlugins::descriptor(
            "c",
            "1.0.0",
            Some(RecordingPlugin::<3>::activate),
            Some(RecordingPlugin::<3>::deactivate),
        ),
    );
    assert_eq!(
        runtime.activation_order("c").expect("activation order"),
        vec!["a", "b", "c"]
    );
    ORDER_EVENTS.lock().expect("events lock").clear();
    runtime.activate_eager().expect("activate eager");
    assert_eq!(
        *ORDER_EVENTS.lock().expect("events lock"),
        vec!["activate-1", "activate-2", "activate-3"]
    );
    assert!(runtime.plugin("a").expect("a").active);
    assert!(runtime.plugin("b").expect("b").active);
    assert!(runtime.plugin("c").expect("c").active);

    runtime.shutdown().expect("shutdown");
    assert_eq!(
        *ORDER_EVENTS.lock().expect("events lock"),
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
    BuiltinFixture::register_order_plugin(
        &mut cyclic,
        "x",
        ActivationPolicy::Explicit,
        &["y"],
        TestPlugins::descriptor(
            "x",
            "1.0.0",
            Some(RecordingPlugin::<4>::activate),
            Some(RecordingPlugin::<4>::deactivate),
        ),
    );
    BuiltinFixture::register_order_plugin(
        &mut cyclic,
        "y",
        ActivationPolicy::Explicit,
        &["x"],
        TestPlugins::descriptor(
            "y",
            "1.0.0",
            Some(RecordingPlugin::<5>::activate),
            Some(RecordingPlugin::<5>::deactivate),
        ),
    );
    ORDER_EVENTS.lock().expect("events lock").clear();
    assert!(matches!(
        cyclic.activate("x"),
        Err(RuntimeError::DependencyCycle { chain }) if chain == vec!["x", "y", "x"]
    ));
    assert!(ORDER_EVENTS.lock().expect("events lock").is_empty());
    assert!(matches!(
        cyclic.activation_order("x"),
        Err(RuntimeError::DependencyCycle { chain }) if chain == vec!["x", "y", "x"]
    ));

    let mut missing = PluginRuntime::new();
    BuiltinFixture::register_order_plugin(
        &mut missing,
        "m",
        ActivationPolicy::Explicit,
        &["ghost"],
        TestPlugins::descriptor(
            "m",
            "1.0.0",
            Some(RecordingPlugin::<6>::activate),
            Some(RecordingPlugin::<6>::deactivate),
        ),
    );
    assert!(matches!(
        missing.activate("m"),
        Err(RuntimeError::MissingDependency { plugin, dependency })
            if plugin == "m" && dependency == "ghost"
    ));
    assert!(!missing.plugin("m").expect("m").active);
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
    let mut runtime = PluginRuntime::new();
    runtime
        .register_document(7, 1, b"hello world".to_vec())
        .expect("register version 1");
    runtime
        .register_document(7, 2, b"hello brave world".to_vec())
        .expect("register version 2");
    let descriptor = TestPlugins::descriptor(
        "fake_syntax",
        "1.0.0",
        Some(FakeSyntax::activate),
        Some(FakeSyntax::deactivate),
    );
    runtime
        .register_builtin(descriptor)
        .expect("register fake syntax");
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
    let provider = Arc::new(CountingProvider::new());
    provider.inner.insert(11, 3, b"custom document".to_vec());
    let mut runtime = PluginRuntime::with_document_provider(provider.clone());
    assert!(matches!(
        runtime.register_document(11, 4, b"x".to_vec()),
        Err(RuntimeError::InvalidState { .. })
    ));
    let descriptor = TestPlugins::descriptor(
        "fake_syntax",
        "1.0.0",
        Some(FakeSyntax::activate),
        Some(FakeSyntax::deactivate),
    );
    runtime
        .register_builtin(descriptor)
        .expect("register fake syntax");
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
    workspace.compile_c("c_plugin.c", "libc_fixture.so", &[]);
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
    workspace.compile_c("missing_symbol.c", "libmissing.so", &[]);
    workspace.compile_c("bad_abi_plugin.c", "libbad_abi.so", &[]);
    workspace.compile_c("bad_abi_plugin.c", "libbad_size.so", &["-DBAD_STRUCT_SIZE"]);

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
    workspace.compile_c("c_plugin.c", "libc_fixture.so", &[]);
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

use test_plugins::TestPlugins;
#[path = "runtime/test_plugins.rs"]
mod test_plugins;
use test_grammar::TestGrammar;
#[path = "runtime/test_grammar.rs"]
mod test_grammar;
use language_plugin::LanguagePlugin;
#[path = "runtime/language_plugin.rs"]
mod language_plugin;
use fake_session::FakeSession;
#[path = "runtime/fake_session.rs"]
mod fake_session;
use fake_syntax::FakeSyntax;
#[path = "runtime/fake_syntax.rs"]
mod fake_syntax;
use failing_plugin::FailingPlugin;
#[path = "runtime/failing_plugin.rs"]
mod failing_plugin;
use duplicate_service_plugin::DuplicateServicePlugin;
#[path = "runtime/duplicate_service_plugin.rs"]
mod duplicate_service_plugin;
use probe_plugin::ProbePlugin;
#[path = "runtime/probe_plugin.rs"]
mod probe_plugin;
use recording_plugin::RecordingPlugin;
#[path = "runtime/recording_plugin.rs"]
mod recording_plugin;
use counting_provider::CountingProvider;
#[path = "runtime/counting_provider.rs"]
mod counting_provider;
use builtin_fixture::BuiltinFixture;
#[path = "runtime/builtin_fixture.rs"]
mod builtin_fixture;

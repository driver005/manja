use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::error::RuntimeError;

use super::*;

struct TestLibraryWorkspace {
    dir: PathBuf,
}

impl TestLibraryWorkspace {
    fn new(name: &str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let stem = Path::new(env!("CARGO_MANIFEST_DIR"));
        let dir = stem.join("../../target/runtime-tests").join(format!(
            "{}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
            name
        ));
        fs::create_dir_all(&dir).expect("create library test workspace");
        Self { dir }
    }

    fn compile_c(&self, source: &str, output: &str, extra: &[&str]) -> PathBuf {
        let source_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures")
            .join(source);
        let output_path = self.dir.join(output);
        if let Some(parent) = output_path.parent() {
            fs::create_dir_all(parent).expect("create output directory");
        }
        let include_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("include");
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
}

impl Drop for TestLibraryWorkspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn plugin_library_loads_valid_descriptor_and_owns_handle() {
    let workspace = TestLibraryWorkspace::new("library_ok");
    let path = workspace.compile_c(
        "record.c",
        "librecord.so",
        &["-DRECORD_N=1", "-DPLUGIN_ID=\"lib_plugin\""],
    );
    let library = PluginLibrary::load(&path).expect("load library");
    assert_eq!(library.descriptor.id, "lib_plugin");
    assert_eq!(library.descriptor.version, "1.0.0");
    assert_eq!(
        library.descriptor.descriptor.plugin_id.as_bytes(),
        b"lib_plugin"
    );
    assert!(library.descriptor.descriptor.activate.is_some());
    assert!(library.descriptor.descriptor.deactivate.is_some());

    let second = PluginLibrary::load(&path).expect("load second handle");
    assert_eq!(second.descriptor.id, library.descriptor.id);
    drop(library);
    assert_eq!(second.descriptor.id, "lib_plugin");
    drop(second);
}

#[test]
fn plugin_library_reports_failing_loads() {
    let workspace = TestLibraryWorkspace::new("library_failures");
    let missing = workspace.dir.join("missing.so");
    match PluginLibrary::load(&missing)
        .err()
        .expect("missing library must fail")
    {
        RuntimeError::LibraryLoad { path, message } => {
            assert_eq!(path, missing);
            assert!(!message.is_empty());
        }
        other => panic!("unexpected error: {other:?}"),
    }

    let directory = workspace.dir.join("directory.so");
    fs::create_dir_all(&directory).expect("create directory");
    assert!(matches!(
        PluginLibrary::load(&directory),
        Err(RuntimeError::LibraryLoad { .. })
    ));

    let missing_symbol = workspace.compile_c("missing.c", "libmissing.so", &[]);
    match PluginLibrary::load(&missing_symbol)
        .err()
        .expect("missing symbol must fail")
    {
        RuntimeError::MissingSymbol { path, symbol } => {
            assert_eq!(path, missing_symbol);
            assert_eq!(symbol, "manja_plugin_descriptor_v1");
        }
        other => panic!("unexpected error: {other:?}"),
    }

    let bad_size = workspace.compile_c("badabi.c", "libbad_size.so", &["-DBAD_STRUCT_SIZE"]);
    assert!(matches!(
        PluginLibrary::load(&bad_size),
        Err(RuntimeError::AbiMismatch { subject, .. }) if subject.contains("struct_size")
    ));

    let bad_id = workspace.compile_c("badabi.c", "libbad_id.so", &["-DBAD_ID_EMPTY"]);
    assert!(matches!(
        PluginLibrary::load(&bad_id),
        Err(RuntimeError::InvalidDescriptor { field, .. }) if field == "plugin_id"
    ));

    let bad_major = workspace.compile_c("badabi.c", "libbad_major.so", &["-DBAD_MAJOR"]);
    assert!(matches!(
        PluginLibrary::load(&bad_major),
        Err(RuntimeError::AbiMismatch { subject, .. }) if subject.contains("abi_major")
    ));

    let bad_minor = workspace.compile_c("badabi.c", "libbad_minor.so", &["-DBAD_MINOR"]);
    assert!(matches!(
        PluginLibrary::load(&bad_minor),
        Err(RuntimeError::AbiMismatch { subject, .. }) if subject.contains("abi_minor")
    ));

    let bad_version = workspace.compile_c("badabi.c", "libbad_version.so", &["-DBAD_VERSION"]);
    assert!(matches!(
        PluginLibrary::load(&bad_version),
        Err(RuntimeError::InvalidDescriptor { field, .. }) if field == "version"
    ));

    let bad_activate =
        workspace.compile_c("badabi.c", "libbad_activate.so", &["-DBAD_NO_ACTIVATE"]);
    assert!(matches!(
        PluginLibrary::load(&bad_activate),
        Err(RuntimeError::InvalidDescriptor { field, .. }) if field == "activate"
    ));
}

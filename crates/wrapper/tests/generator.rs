use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use wrapper::{Generator, GeneratorError, Schema};

struct TestDir {
    path: PathBuf,
}

impl TestDir {
    fn new(name: &str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let workspace = Self::workspace_root();
        let path = workspace.join("target/wrapper-tests").join(format!(
            "{}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
            name
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create test directory");
        Self { path }
    }

    fn workspace_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .expect("canonical workspace root")
    }

    fn path(&self) -> &Path {
        &self.path
    }

    fn write(&self, relative: &str, contents: &str) -> PathBuf {
        let path = self.path.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create parent directory");
        }
        fs::write(&path, contents).expect("write test file");
        path
    }

    fn copy_schema(&self) {
        let source = Self::workspace_root().join("abi/plugin.v1.toml");
        let contents = fs::read_to_string(source).expect("read schema");
        self.write("abi/plugin.v1.toml", &contents);
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

struct Commands;

impl Commands {
    fn wrapper() -> PathBuf {
        PathBuf::from(env!("CARGO_BIN_EXE_wrapper"))
    }

    fn cc(source: &Path, include: &Path, output: &Path, shared: bool) -> std::process::Output {
        let compiler = std::env::var("CC").unwrap_or_else(|_| "cc".to_owned());
        let mut command = Command::new(compiler);
        command
            .arg("-std=c11")
            .arg("-Wall")
            .arg("-Wextra")
            .arg("-Wpedantic")
            .arg("-Werror")
            .arg("-I")
            .arg(include);
        if shared {
            command
                .arg("-shared")
                .arg("-fPIC")
                .arg(source)
                .arg("-o")
                .arg(output);
        } else {
            command.arg(source).arg("-o").arg(output);
        }
        command.output().expect("run C compiler")
    }
}

#[test]
fn generation_is_deterministic_and_marked_generated() {
    let root = TestDir::workspace_root();
    let generator = Generator::open(&root).expect("open workspace generator");
    let first = generator.render().expect("first render");
    let second = generator.render().expect("second render");
    assert_eq!(first, second, "generation must be deterministic");
    assert_eq!(first.len(), 4);
    for (path, contents) in &first {
        assert!(
            contents.starts_with("// @generated"),
            "{path} is missing @generated marker"
        );
        assert!(
            !contents.contains("Generated on"),
            "{path} contains a timestamp"
        );
    }
    let header = first
        .get("include/manja/plugin.h")
        .expect("generated header present");
    assert!(header.contains("#define MANJA_PLUGIN_ABI_MAJOR 1u"));
    assert!(header.contains("struct ManjaHostApiV1"));
    let lib = first
        .get("crates/abi/src/lib.rs")
        .expect("generated lib present");
    assert!(lib.contains("pub struct PluginAbi;"));
    assert!(lib.contains("pub type ManjaPluginDescriptorFn"));
    assert!(lib.contains("export_plugin_descriptor"));
    let glue = first
        .get("crates/abi/src/glue.rs")
        .expect("generated glue present");
    assert!(glue.contains("pub trait HostHandler"));
    assert!(glue.contains("pub struct HostGlue<H>"));
    assert!(glue.contains("pub trait SyntaxServiceHandler"));
    assert!(glue.contains("pub struct SyntaxServiceGlue<H>"));
}

#[test]
fn cli_check_passes_for_workspace_outputs() {
    let output = Command::new(Commands::wrapper())
        .arg("check")
        .current_dir(TestDir::workspace_root())
        .output()
        .expect("run wrapper check");
    assert!(
        output.status.success(),
        "wrapper check failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn cli_generate_and_check_round_trip_and_detect_stale_outputs() {
    let dir = TestDir::new("roundtrip");
    dir.copy_schema();
    let binary = Commands::wrapper();

    let output = Command::new(&binary)
        .arg("--root")
        .arg(dir.path())
        .arg("generate")
        .output()
        .expect("run wrapper generate");
    assert!(
        output.status.success(),
        "wrapper generate failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let header_path = dir.path().join("include/manja/plugin.h");
    assert!(header_path.is_file());
    assert!(dir.path().join("crates/abi/src/lib.rs").is_file());

    let output = Command::new(&binary)
        .arg("check")
        .arg("--root")
        .arg(dir.path())
        .output()
        .expect("run wrapper check");
    assert!(
        output.status.success(),
        "wrapper check failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let mut stale = fs::read_to_string(&header_path).expect("read header");
    stale.push('\n');
    fs::write(&header_path, stale).expect("mutate header");
    let output = Command::new(&binary)
        .arg("check")
        .arg("--root")
        .arg(dir.path())
        .output()
        .expect("run stale wrapper check");
    assert!(!output.status.success(), "check must fail on stale output");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("out of date"),
        "unexpected stderr: {stderr}"
    );
    assert!(stderr.contains("include/manja/plugin.h"));
}

#[test]
fn schema_validation_reports_parse_and_semantic_errors() {
    let root = TestDir::workspace_root();
    let source = fs::read_to_string(root.join("abi/plugin.v1.toml")).expect("read schema");

    let syntax_error = Schema::parse("schema_version = [").expect_err("malformed TOML fails");
    assert!(matches!(syntax_error, GeneratorError::Schema(_)));
    assert!(syntax_error.to_string().contains("parse failed"));

    let unknown_type_source =
        source.replacen("type = \"ManjaString\"", "type = \"ManjaMissingType\"", 1);
    let error = Schema::parse(&unknown_type_source).expect_err("unknown type fails");
    assert!(matches!(error, GeneratorError::Schema(_)));
    assert!(error.to_string().contains("ManjaMissingType"));

    let duplicate_struct =
        source.replacen("name = \"ManjaByteRange\"", "name = \"ManjaString\"", 1);
    let error = Schema::parse(&duplicate_struct).expect_err("duplicate struct fails");
    assert!(error.to_string().contains("duplicate struct"));

    let missing_required = source.replacen(
        "name = \"ManjaByteRange\"",
        "name = \"ManjaByteRangeRenamed\"",
        1,
    );
    let error = Schema::parse(&missing_required).expect_err("missing required type fails");
    assert!(error.to_string().contains("ManjaByteRange"));

    let invalid_panic = source.replacen("panic = \"ignore\"", "panic = \"error\"", 1);
    let error = Schema::parse(&invalid_panic).expect_err("invalid panic policy fails");
    assert!(error.to_string().contains("panic"));

    let missing_output = source.replacen("rust_tests = \"crates/abi/src/tests.rs\"", "", 1);
    let error = Schema::parse(&missing_output).expect_err("missing output fails");
    assert!(matches!(error, GeneratorError::Schema(_)));
}

#[test]
fn generated_c_header_is_c11_clean_and_builds_c_plugin_fixture() {
    let dir = TestDir::new("c-header");
    dir.copy_schema();
    let generator = Generator::open(dir.path()).expect("open temp generator");
    generator.generate().expect("generate into temp root");
    let include = dir.path().join("include");
    let check_source = dir.write(
        "header_check.c",
        r#"#include "manja/plugin.h"
#include <stddef.h>
_Static_assert(MANJA_PLUGIN_ABI_MAJOR == 1u, "major");
_Static_assert(MANJA_PLUGIN_ABI_MINOR == 0u, "minor");
_Static_assert(MANJA_GRAMMAR_ABI_VERSION == 15u, "grammar");
_Static_assert(MANJA_OK == 0, "ok");
_Static_assert(MANJA_ERR_INTERNAL == -8, "internal");
_Static_assert(sizeof(ManjaString) == 2u * sizeof(size_t), "string size");
_Static_assert(offsetof(ManjaLanguageDescriptorV1, get_grammar) <
               sizeof(ManjaLanguageDescriptorV1), "get_grammar offset");
int main(void) { return 0; }
"#,
    );
    let check_binary = dir.path().join("header_check");
    let output = Commands::cc(&check_source, &include, &check_binary, false);
    assert!(
        output.status.success(),
        "C11 header check failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let fixture = TestDir::workspace_root().join("crates/runtime/fixtures/c_plugin.c");
    let library = dir.path().join("libc_fixture.so");
    let output = Commands::cc(&fixture, &include, &library, true);
    assert!(
        output.status.success(),
        "C plugin fixture compilation failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(library.is_file());
}

#[test]
fn generator_sources_avoid_direct_line_formatting_and_use_prettyplease() {
    let root = TestDir::workspace_root();
    let src_root = root.join("crates/wrapper/src");
    let banned = concat!("write", "ln", "!");
    let mut stack = vec![src_root.clone()];
    let mut files = Vec::new();
    while let Some(directory) = stack.pop() {
        for entry in fs::read_dir(&directory).expect("read wrapper source directory") {
            let entry = entry.expect("read wrapper source entry");
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
                files.push(path);
            }
        }
    }
    assert!(!files.is_empty(), "wrapper source files must exist");
    for path in &files {
        let contents = fs::read_to_string(path).expect("read wrapper source file");
        assert!(
            !contents.contains(banned),
            "{} must not emit lines with formatting macros",
            path.display()
        );
    }

    for name in ["emit_rust.rs", "emit_glue.rs", "emit_tests.rs"] {
        let contents = fs::read_to_string(src_root.join(name)).expect("read Rust emitter");
        assert!(
            contents.contains("quote!"),
            "{name} must build tokens with quote!"
        );
        assert!(
            contents.contains("format_ident!"),
            "{name} must derive identifiers with format_ident!"
        );
        assert!(
            contents.contains("RustSupport"),
            "{name} must render through the shared prettyplease pipeline"
        );
        assert!(
            !contents.contains("push_str("),
            "{name} must not build Rust source with direct string appends"
        );
    }
    let support =
        fs::read_to_string(src_root.join("rust_support.rs")).expect("read Rust support module");
    assert!(support.contains("prettyplease::unparse"));
    assert!(support.contains("syn::parse2"));
    assert!(support.contains("quote_spanned!"));
}

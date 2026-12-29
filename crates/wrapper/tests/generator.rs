use std::fs;
use std::process::Command;

use wrapper::{Generator, GeneratorError, Schema};

#[path = "generator/commands.rs"]
mod commands;
#[path = "generator/dir.rs"]
mod dir;

use commands::Commands;
use dir::TestDir;

#[test]
fn generation_is_deterministic_and_marked_generated() {
    let root = TestDir::workspace_root();
    let generator = Generator::open(&root).expect("open workspace generator");
    let first = generator.render().expect("first render");
    let second = generator.render().expect("second render");
    assert_eq!(first, second, "generation must be deterministic");
    assert!(
        first.len() > 6,
        "generated output includes split types, constants, glue, and test modules"
    );
    let struct_pattern = "struct ";
    for (path, contents) in &first {
        assert!(
            contents.starts_with("// @generated"),
            "{path} is missing @generated marker"
        );
        assert!(
            !contents.contains("Generated on"),
            "{path} contains a timestamp"
        );
        if path.ends_with(".rs") && !path.ends_with("/types.rs") {
            let struct_count = contents
                .lines()
                .filter(|line| {
                    let trimmed = line.trim_start();
                    trimmed.starts_with(struct_pattern) || trimmed.starts_with("pub struct ")
                })
                .count();
            assert!(
                struct_count <= 1,
                "{path} defines {struct_count} structs; keep one behavior-bearing struct per file"
            );
        }
    }
    let header = first
        .get("include/manja/plugin.h")
        .expect("generated header present");
    assert!(header.contains("#define MANJA_PLUGIN_ABI_MAJOR 1u"));
    assert!(header.contains("struct ManjaHostApiV1"));
    let types = first
        .get("crates/abi/src/types.rs")
        .expect("generated types module present");
    let types_struct_count = types
        .lines()
        .filter(|line| line.trim_start().starts_with("pub struct "))
        .count();
    assert!(
        types_struct_count > 1,
        "types.rs must consolidate all ABI type declarations"
    );
    assert!(types.contains("pub struct PluginAbi;"));
    assert!(types.contains("pub struct ManjaStatus;"));
    assert!(types.contains("pub struct ManjaString"));
    assert!(types.contains("pub type ManjaSyntaxSession"));
    assert!(types.contains("pub type ManjaPluginDescriptorFn"));
    assert!(
        !types.contains("impl "),
        "types.rs must not contain functions"
    );
    assert!(
        !types.contains("pub const "),
        "types.rs must not contain constants"
    );
    let consts = first
        .get("crates/abi/src/consts.rs")
        .expect("generated constants module present");
    assert!(consts.contains("impl PluginAbi"));
    assert!(consts.contains("impl ManjaStatus"));
    assert!(consts.contains("pub const EMPTY_STRING: ManjaString = ManjaString::empty();"));
    assert!(consts.contains("pub const MAJOR: u32 = 1;"));
    assert!(consts.contains("include_str!("));
    assert!(
        !consts.contains("pub struct "),
        "consts.rs must not define types"
    );
    let lib = first
        .get("crates/abi/src/lib.rs")
        .expect("generated lib present");
    assert!(lib.contains("mod consts;"));
    assert!(lib.contains("mod types;"));
    assert!(lib.contains("pub use consts::*;"));
    assert!(lib.contains("pub use types::*;"));
    assert!(lib.contains("impl ManjaString"));
    assert!(lib.contains("impl ManjaPluginDescriptorV1"));
    assert!(lib.contains("export_plugin_descriptor"));
    assert!(
        !lib.contains("pub struct "),
        "lib.rs must not define structs"
    );
    let lib_constants = lib
        .lines()
        .filter(|line| {
            let trimmed = line.trim_start();
            trimmed.starts_with("pub const ") && !trimmed.contains(" fn ")
        })
        .count();
    assert_eq!(lib_constants, 0, "lib.rs must not define constants");
    let glue = first
        .get("crates/abi/src/glue.rs")
        .expect("generated glue present");
    assert!(glue.contains("pub trait HostHandler"));
    assert!(glue.contains("pub struct HostGlue<H>"));
    assert!(glue.contains("pub trait SyntaxServiceHandler"));
    assert!(glue.contains("mod syntaxglue;"));
    let syntax_glue = first
        .get("crates/abi/src/syntaxglue.rs")
        .expect("generated syntax glue module present");
    assert!(syntax_glue.contains("pub struct SyntaxServiceGlue<H>"));
    assert!(!first.contains_key("crates/abi/src/glue/syntax.rs"));
    assert!(!first.contains_key("crates/abi/src/tests/types.rs"));
    for path in first.keys() {
        if path.ends_with("/types.rs") {
            assert_eq!(
                path, "crates/abi/src/types.rs",
                "nested types.rs files are not allowed"
            );
        }
    }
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
fn cli_generate_removes_stale_generated_files_and_check_reports_them() {
    let dir = TestDir::new("stale-generated");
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

    let stale = dir.write(
        "crates/abi/src/obsolete.rs",
        "// @generated by wrapper from abi/plugin.v1.toml - do not edit.\n\npub struct Obsolete;\n",
    );
    let nested_stale = dir.write(
        "crates/abi/src/tests/obsolete.rs",
        "// @generated by wrapper from abi/plugin.v1.toml - do not edit.\n\npub struct ObsoleteGlue;\n",
    );
    let handwritten = dir.write(
        "crates/abi/src/handwritten.rs",
        "// hand-written module retained by generator cleanup.\n",
    );

    let output = Command::new(&binary)
        .arg("check")
        .arg("--root")
        .arg(dir.path())
        .output()
        .expect("run wrapper check with stale generated files");
    assert!(
        !output.status.success(),
        "check must fail when stale generated files exist"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("crates/abi/src/obsolete.rs")
            && stderr.contains("crates/abi/src/tests/obsolete.rs"),
        "stale files must be reported: {stderr}"
    );
    assert!(
        stderr.contains("out of date"),
        "stale generated files must be reported as out of date: {stderr}"
    );

    let output = Command::new(&binary)
        .arg("--root")
        .arg(dir.path())
        .arg("generate")
        .output()
        .expect("run wrapper generate to clean stale files");
    assert!(
        output.status.success(),
        "wrapper generate cleanup failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!stale.exists(), "stale generated file must be removed");
    assert!(
        !nested_stale.exists(),
        "nested stale generated file must be removed"
    );
    assert!(
        handwritten.exists(),
        "non-generated hand-written file must be retained"
    );

    let output = Command::new(&binary)
        .arg("check")
        .arg("--root")
        .arg(dir.path())
        .output()
        .expect("run wrapper check after cleanup");
    assert!(
        output.status.success(),
        "wrapper check failed after cleanup: {}",
        String::from_utf8_lossy(&output.stderr)
    );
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

    let fixture = TestDir::workspace_root().join("crates/runtime/fixtures/cplugin.c");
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

    for name in ["emit/rust.rs", "emit/glue.rs", "emit/tests.rs"] {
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
        fs::read_to_string(src_root.join("support.rs")).expect("read Rust support module");
    assert!(support.contains("prettyplease::unparse"));
    assert!(support.contains("syn::parse2"));
    assert!(support.contains("quote_spanned!"));
}

#[test]
fn source_layout_avoids_nested_types_and_single_file_dirs() {
    let root = TestDir::workspace_root();
    for crate_name in ["wrapper", "abi"] {
        let src = root.join("crates").join(crate_name).join("src");
        let mut stack = vec![src.clone()];
        while let Some(directory) = stack.pop() {
            let mut file_count = 0;
            for entry in fs::read_dir(&directory).expect("read source directory") {
                let entry = entry.expect("read source entry");
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
                    file_count += 1;
                    if path.file_name().and_then(|name| name.to_str()) == Some("types.rs") {
                        assert_eq!(
                            directory,
                            src,
                            "{} must be the only types.rs and live at the crate root",
                            path.display()
                        );
                    }
                }
            }
            if directory != src {
                assert!(
                    file_count != 1,
                    "{} contains only one source file and must be folded into its parent",
                    directory.display()
                );
            }
        }
    }
}

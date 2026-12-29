#[allow(dead_code)]
#[path = "support/dir.rs"]
mod dir;
#[allow(dead_code)]
#[path = "support/fixture.rs"]
mod fixture;

use std::fs;

use dir::TestDir;
use fixture::Fixture;
use wrapper::{Generator, GeneratorError, Schema};

#[test]
fn generation_is_deterministic_and_marked_generated() {
    let root = TestDir::workspace_root();
    let generator = Generator::open(&root).expect("open workspace generator");
    let first = generator.render().expect("first render");
    let second = generator.render().expect("second render");
    assert_eq!(first, second, "generation must be deterministic");
    assert!(
        first.len() > 6,
        "generated output includes split types, constants, glue, tests, and helpers"
    );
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
                    trimmed.starts_with("struct ") || trimmed.starts_with("pub struct ")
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
    assert!(types.contains("pub struct BracketPairInfo"));
    assert!(types.contains("pub struct PluginDescriptor"));
    assert!(types.contains("pub struct LanguageDescriptor"));
    assert!(types.contains("pub struct SyntaxService"));
    assert!(types.contains("pub struct DocumentService"));
    assert!(types.contains("pub struct LanguageService"));
    assert!(types.contains("pub struct ManjaDocumentServiceV1"));
    assert!(types.contains("pub struct ManjaLanguageServiceV1"));
    assert!(types.contains("pub enum AbiError"));
    assert!(types.contains("pub type ManjaSession"));
    assert!(types.contains("pub type ManjaPluginDescriptorFn"));
    assert!(types.contains("pub trait ServiceVtable"));
    assert!(types.contains("const MULTIPLE: bool;"));
    assert!(types.contains("pub enum SyntaxCall"));
    assert!(types.contains("pub enum SyntaxReply"));
    assert!(types.contains("pub enum DocumentCall"));
    assert!(types.contains("pub enum DocumentReply"));
    assert!(types.contains("pub enum LanguageCall"));
    assert!(types.contains("pub enum LanguageReply"));
    assert!(types.contains("Descriptor(*const ManjaLanguageDescriptorV1)"));
    assert!(types.contains("use macros::{Require, Validate};"));
    assert!(types.contains("#[validate("));
    assert!(types.contains("#[require("));
    assert_eq!(types.matches("Validate, Require)]").count(), 6);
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
    assert!(consts.contains("pub const MAX_STRING_BYTES: usize = 16 * 1024 * 1024;"));
    assert!(consts.contains("pub const MAX_ARRAY_ITEMS: usize = 65_536;"));
    assert!(consts.contains("pub const MAJOR: u32 = 1;"));
    assert!(consts.contains("pub const MINOR: u32 = 1;"));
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
    assert!(lib.contains("mod convert;"));
    assert!(lib.contains("mod service;"));
    assert!(lib.contains("pub use consts::*;"));
    assert!(lib.contains("pub use types::*;"));
    assert!(lib.contains("pub use convert::*;"));
    assert!(lib.contains("pub use service::*;"));
    assert!(lib.contains("impl ManjaString"));
    assert!(lib.contains("impl ManjaPluginDescriptorV1"));
    assert!(lib.contains("export_plugin_descriptor"));
    assert!(
        !lib.contains("pub struct "),
        "lib.rs must not define structs"
    );
    assert!(
        !lib.contains("#[cfg(test)]") && !lib.contains("mod tests;"),
        "lib.rs must not declare src test modules"
    );
    let lib_constants = lib
        .lines()
        .filter(|line| {
            let trimmed = line.trim_start();
            trimmed.starts_with("pub const ") && !trimmed.contains(" fn ")
        })
        .count();
    assert_eq!(lib_constants, 0, "lib.rs must not define constants");

    let convert = first
        .get("crates/abi/src/convert.rs")
        .expect("generated conversion module present");
    assert!(convert.contains("pub struct AbiConvert;"));
    assert!(convert.contains("impl AbiError"));
    assert!(convert.contains("impl ManjaPluginDescriptorV1"));
    assert!(convert.contains("pub unsafe fn to_rust"));
    assert!(convert.contains("value.validate()?;"));
    assert!(convert.contains("value.require()?;"));
    assert!(!convert.contains("pub fn validate(&self)"));
    assert!(!convert.contains("pub fn require(&self)"));
    assert!(convert.contains("impl ServiceVtable for SyntaxService"));
    assert!(convert.contains("impl ServiceVtable for DocumentService"));
    assert!(convert.contains("impl ServiceVtable for LanguageService"));
    assert!(convert.contains("const MULTIPLE: bool = true;"));
    assert!(convert.contains("const MULTIPLE: bool = false;"));
    assert!(
        convert.contains("let mut out_value: *const ManjaLanguageDescriptorV1 = std::ptr::null();")
    );
    assert!(convert.contains("SyntaxCall::CreateSession"));
    assert!(convert.contains("DocumentCall::Read"));
    assert!(convert.contains("LanguageCall::Descriptor {}"));
    assert!(convert.contains("Ok(LanguageReply::Descriptor(out_value))"));

    let glue = first
        .get("crates/abi/src/glue.rs")
        .expect("generated glue present");
    assert!(glue.contains("pub trait HostHandler"));
    assert!(glue.contains("pub struct HostGlue<H>"));
    assert!(glue.contains("pub trait SyntaxServiceHandler"));
    assert!(glue.contains("pub trait DocumentServiceHandler"));
    assert!(glue.contains("pub trait LanguageServiceHandler"));
    assert!(glue.contains("mod syntaxglue;"));
    assert!(glue.contains("mod documentserviceglue;"));
    assert!(glue.contains("mod languageserviceglue;"));
    let syntax_glue = first
        .get("crates/abi/src/syntaxglue.rs")
        .expect("generated syntax glue module present");
    assert!(syntax_glue.contains("pub struct SyntaxServiceGlue<H>"));
    let document_glue = first
        .get("crates/abi/src/documentserviceglue.rs")
        .expect("generated document service glue module present");
    assert!(document_glue.contains("pub struct DocumentServiceGlue<H>"));
    let language_glue = first
        .get("crates/abi/src/languageserviceglue.rs")
        .expect("generated language service glue module present");
    assert!(language_glue.contains("pub struct LanguageServiceGlue<H>"));
    assert!(language_glue.contains("trampoline_descriptor"));
    assert!(!first.contains_key("crates/abi/src/glue/syntax.rs"));

    let service = first
        .get("crates/abi/src/service.rs")
        .expect("generated generic service module present");
    assert!(service.contains("pub trait ServiceEntrySource: Send + Sync"));
    assert!(service.contains("pub trait ServiceErrorFactory: Sized"));
    assert!(
        service.contains(
            "pub struct PluginService<S: ServiceVtable + 'static, E: ServiceErrorFactory>"
        )
    );
    assert!(service.contains("pub fn compute(&self, call: S::Call) -> Result<S::Reply, E>"));
    assert!(service.contains("// SAFETY:"));
    assert!(service.contains("validated at registration"));
    assert!(service.contains("fn service_status(plugin_id: &str, status: i32) -> Self;"));
    assert!(!service.contains("pub enum "));

    let tests = first
        .get("crates/abi/tests/contract.rs")
        .expect("generated tests module present");
    assert!(tests.contains("use abi::*;"));
    assert!(!tests.contains("use crate::*;"));
    assert!(tests.contains("abi::export_plugin_descriptor!"));
    assert!(tests.contains("struct ExportDescriptor"));
    assert!(tests.contains("ManjaString::from_text"));
    assert!(!first.contains_key("crates/abi/src/tests.rs"));
    assert!(!first.contains_key("crates/abi/tests/contract/types.rs"));
    for module in [
        "callbacks",
        "source",
        "host",
        "syntax",
        "document",
        "language",
        "traits",
        "convert",
        "service",
    ] {
        let path = format!("crates/abi/tests/contract/{module}.rs");
        assert!(first.contains_key(&path), "missing generated helper {path}");
    }
    let service_tests = first
        .get("crates/abi/tests/contract/service.rs")
        .expect("generated service tests present");
    assert!(service_tests.contains("service_vtable_multiple_flags_match_schema"));
    assert!(service_tests.contains("language_service_compute_dispatches_descriptor_reply"));
    assert!(service_tests.contains("LanguageCall::Descriptor {}"));
    assert!(service_tests.contains("LanguageReply::Descriptor(expected)"));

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
fn generator_accessors_and_output_paths_are_exposed() {
    let root = TestDir::workspace_root();
    let generator = Generator::open(&root).expect("open workspace generator");
    assert_eq!(generator.root(), root.as_path());
    assert_eq!(generator.schema().schema_version, 1);
    assert_eq!(
        generator.schema().outputs.rust_tests,
        "crates/abi/tests/contract.rs"
    );

    let schema = Fixture::workspace().parsed();
    let custom = Generator::new("/tmp/custom-root", schema.clone());
    assert_eq!(custom.root().to_string_lossy(), "/tmp/custom-root");
    assert_eq!(custom.schema().outputs.header, schema.outputs.header);
    assert_eq!(
        custom.schema().outputs.rust_types(),
        "crates/abi/src/types.rs"
    );
    assert_eq!(
        custom.schema().outputs.rust_consts(),
        "crates/abi/src/consts.rs"
    );
    assert_eq!(
        custom.schema().outputs.rust_service(),
        "crates/abi/src/service.rs"
    );

    let missing_root = TestDir::new("missing-root");
    let error = match Generator::open(missing_root.path()) {
        Ok(_) => panic!("missing schema must fail"),
        Err(error) => error,
    };
    assert!(matches!(error, GeneratorError::Io { .. }));
    assert!(error.to_string().contains("plugin.v1.toml"));

    let missing_path = missing_root.path().join("abi/plugin.v1.toml");
    let error = Schema::load(&missing_path).expect_err("missing schema load fails");
    assert!(matches!(error, GeneratorError::Io { .. }));
}

#[test]
fn rustfmt_pipeline_formats_generated_outputs_and_reports_failures() {
    let dir = TestDir::new("rustfmt-pipeline");
    dir.copy_schema();
    let generator = Generator::open(dir.path()).expect("open temp generator");
    let rendered = generator.render().expect("render without rustfmt.toml");
    assert!(!rendered.is_empty());
    for (path, contents) in &rendered {
        if path.ends_with(".rs") {
            syn::parse_file(contents)
                .unwrap_or_else(|error| panic!("{path} is not valid Rust: {error}"));
            assert!(contents.starts_with("// @generated"));
        }
    }

    dir.write("rustfmt.toml", "max_width = \"not-a-number\"\n");
    let error = generator
        .render()
        .expect_err("invalid rustfmt configuration must fail rendering");
    assert!(matches!(error, GeneratorError::Output(_)));
    assert!(error.to_string().contains("rustfmt failed"));
}

#[test]
fn generator_rejects_degenerate_include_path_configuration() {
    let dir = TestDir::new("include-path");
    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "header = \"include/manja/plugin.h\"",
        "header = \"crates/abi/src\"",
    );
    dir.write("abi/plugin.v1.toml", fixture.source());
    let generator = Generator::open(dir.path()).expect("open mutated generator");
    let error = generator
        .render()
        .expect_err("header occupying consts directory yields no include path");
    assert!(matches!(error, GeneratorError::Output(_)));
    assert!(error.to_string().contains("could not compute include path"));
}

#[test]
fn generate_and_check_round_trip_detects_missing_and_modified_outputs() {
    let dir = TestDir::new("roundtrip");
    dir.copy_schema();
    let generator = Generator::open(dir.path()).expect("open temp generator");
    let missing = generator.check().expect_err("missing outputs fail check");
    assert!(missing.to_string().contains("is missing"));

    generator.generate().expect("generate into temp root");
    assert!(dir.path().join("include/manja/plugin.h").is_file());
    assert!(dir.path().join("crates/abi/src/lib.rs").is_file());
    assert!(dir.path().join("crates/abi/src/service.rs").is_file());
    assert!(dir.path().join("crates/abi/tests/contract.rs").is_file());
    assert!(
        dir.path()
            .join("crates/abi/tests/contract/host.rs")
            .is_file()
    );
    generator.check().expect("fresh outputs pass check");

    let service_path = dir.path().join("crates/abi/src/service.rs");
    let service = fs::read_to_string(&service_path).expect("read service module");
    fs::write(&service_path, format!("{service}\n// edited\n")).expect("mutate service module");
    let service_changed = generator
        .check()
        .expect_err("modified generic service module fails check");
    assert!(
        service_changed
            .to_string()
            .contains("crates/abi/src/service.rs is out of date")
    );
    generator
        .generate()
        .expect("regenerate after service mutation");
    generator
        .check()
        .expect("regenerated service module passes check");

    let header_path = dir.path().join("include/manja/plugin.h");
    let mut stale = fs::read_to_string(&header_path).expect("read header");
    stale.push('\n');
    fs::write(&header_path, stale).expect("mutate header");
    let changed = generator.check().expect_err("modified header fails check");
    let message = changed.to_string();
    assert!(
        message.contains("out of date"),
        "unexpected error: {message}"
    );
    assert!(message.contains("include/manja/plugin.h"));
    generator.generate().expect("regenerate after mutation");
    generator.check().expect("regenerated outputs pass check");
}

#[test]
fn generate_removes_stale_generated_files_in_source_and_test_trees() {
    let dir = TestDir::new("stale-generated");
    dir.copy_schema();
    let generator = Generator::open(dir.path()).expect("open temp generator");
    generator.generate().expect("generate into temp root");

    let stale = dir.write(
        "crates/abi/src/obsolete.rs",
        "// @generated by wrapper from abi/plugin.v1.toml - do not edit.\n\npub struct Obsolete;\n",
    );
    let nested_stale = dir.write(
        "crates/abi/src/tests/obsolete.rs",
        "// @generated by wrapper from abi/plugin.v1.toml - do not edit.\n\npub struct ObsoleteGlue;\n",
    );
    let test_stale = dir.write(
        "crates/abi/tests/obsolete.rs",
        "// @generated by wrapper from abi/plugin.v1.toml - do not edit.\n\npub struct ObsoleteTest;\n",
    );
    let nested_test_stale = dir.write(
        "crates/abi/tests/contract/obsolete.rs",
        "// @generated by wrapper from abi/plugin.v1.toml - do not edit.\n\npub struct ObsoleteContract;\n",
    );
    let handwritten = dir.write(
        "crates/abi/src/handwritten.rs",
        "// hand-written module retained by generator cleanup.\n",
    );
    let handwritten_test = dir.write(
        "crates/abi/tests/handwritten.rs",
        "// hand-written test module retained by generator cleanup.\n",
    );

    let error = generator
        .check()
        .expect_err("check fails with stale generated files");
    let message = error.to_string();
    for relative in [
        "crates/abi/src/obsolete.rs",
        "crates/abi/src/tests/obsolete.rs",
        "crates/abi/tests/obsolete.rs",
        "crates/abi/tests/contract/obsolete.rs",
    ] {
        assert!(
            message.contains(relative),
            "stale file not reported: {message}"
        );
    }
    assert!(
        message.contains("out of date"),
        "stale files marked out of date"
    );

    generator.generate().expect("generate cleans stale files");
    assert!(!stale.exists(), "stale source file must be removed");
    assert!(
        !nested_stale.exists(),
        "nested stale source file must be removed"
    );
    assert!(!test_stale.exists(), "stale test file must be removed");
    assert!(
        !nested_test_stale.exists(),
        "nested stale test file must be removed"
    );
    assert!(
        dir.path().join("crates/abi/src/service.rs").is_file(),
        "generated service module must survive stale cleanup"
    );
    assert!(
        !dir.path().join("crates/abi/src/obsolete.rs").exists(),
        "stale generated service sibling must be removed"
    );
    assert!(
        !dir.path().join("crates/abi/src/tests").exists(),
        "empty stale source directory must be removed"
    );
    assert!(
        handwritten.exists(),
        "hand-written source file must be retained"
    );
    assert!(
        handwritten_test.exists(),
        "hand-written test file must be retained"
    );
    generator.check().expect("check passes after stale cleanup");
}

#[test]
fn service_call_and_reply_enums_render_from_schema_metadata() {
    let root = TestDir::workspace_root();
    let mut fixture = Fixture::workspace();
    fixture.mutate(
        "call_enum = \"SyntaxCall\"\nreply_enum = \"SyntaxReply\"",
        "call_enum = \"CustomCall\"\nreply_enum = \"CustomReply\"",
    );
    fixture.mutate("variant = \"CreateSession\"", "variant = \"OpenSession\"");
    fixture.mutate(
        "reply = { variant = \"Session\", kind = \"out\", param = \"out_session\" }",
        "reply = { variant = \"Handle\", kind = \"out\", param = \"out_session\" }",
    );
    let generator = Generator::new(&root, fixture.parsed());
    let rendered = generator.render().expect("render mutated schema");
    let types = rendered
        .get("crates/abi/src/types.rs")
        .expect("generated types present");
    assert!(types.contains("pub enum CustomCall"));
    assert!(types.contains("OpenSession"));
    assert!(types.contains("pub enum CustomReply"));
    assert!(types.contains("Handle(ManjaSession)"));
    assert!(!types.contains("pub enum SyntaxCall"));
    let convert = rendered
        .get("crates/abi/src/convert.rs")
        .expect("generated convert present");
    assert!(convert.contains("type Call = CustomCall;"));
    assert!(convert.contains("type Reply = CustomReply;"));
    assert!(convert.contains("CustomCall::OpenSession"));
    assert!(convert.contains("CustomReply::Handle(out_value)"));
}

#[test]
fn service_interfaces_emit_multiple_flag_and_pointer_out_defaults() {
    let root = TestDir::workspace_root();
    let generator = Generator::open(&root).expect("open workspace generator");
    let rendered = generator.render().expect("render workspace");
    let convert = rendered
        .get("crates/abi/src/convert.rs")
        .expect("generated convert present");
    assert!(convert.contains("impl ServiceVtable for LanguageService"));
    assert!(convert.contains("const MULTIPLE: bool = true;"));
    assert!(
        convert.contains("let mut out_value: *const ManjaLanguageDescriptorV1 = std::ptr::null();")
    );

    let mut mutable_out = Fixture::workspace();
    mutable_out.mutate(
        "{ name = \"out_language\", type = \"*mut *const ManjaLanguageDescriptorV1\" }",
        "{ name = \"out_language\", type = \"*mut *mut c_void\" }",
    );
    let mutable_rendered = Generator::new(&root, mutable_out.parsed())
        .render()
        .expect("render mutable pointer out target");
    let mutable_convert = mutable_rendered
        .get("crates/abi/src/convert.rs")
        .expect("generated convert present");
    assert!(mutable_convert.contains("let mut out_value: *mut c_void = std::ptr::null_mut();"));
    assert!(mutable_convert.contains("const MULTIPLE: bool = true;"));

    let mut singleton = Fixture::workspace();
    singleton.mutate("multiple = true", "multiple = false");
    let singleton_rendered = Generator::new(&root, singleton.parsed())
        .render()
        .expect("render singleton language service");
    let singleton_convert = singleton_rendered
        .get("crates/abi/src/convert.rs")
        .expect("generated convert present");
    let language_impl = singleton_convert
        .split("impl ServiceVtable for LanguageService")
        .nth(1)
        .expect("language service vtable implementation");
    assert!(language_impl.contains("const MULTIPLE: bool = false;"));
    assert!(!language_impl.contains("const MULTIPLE: bool = true;"));
}

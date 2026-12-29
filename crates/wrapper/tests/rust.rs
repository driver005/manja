#[allow(dead_code)]
#[path = "support/dir.rs"]
mod dir;

use dir::TestDir;
use wrapper::Generator;

#[test]
fn generated_rust_library_contains_helpers_macros_and_no_test_module() {
    let root = TestDir::workspace_root();
    let generator = Generator::open(&root).expect("open workspace generator");
    let rendered = generator.render().expect("render workspace");
    let lib = rendered
        .get("crates/abi/src/lib.rs")
        .expect("generated lib present");

    assert!(lib.contains("mod consts;"));
    assert!(lib.contains("mod types;"));
    assert!(lib.contains("mod convert;"));
    assert!(lib.contains("pub use consts::*;"));
    assert!(lib.contains("pub use types::*;"));
    assert!(lib.contains("pub use convert::*;"));
    assert!(lib.contains("mod glue;"));
    assert!(!lib.contains("#[cfg(test)]"));
    assert!(!lib.contains("mod tests;"));

    for helper in [
        "pub const fn empty()",
        "pub fn from_text(value: &str)",
        "pub const fn from_bytes(value: &[u8])",
        "pub fn as_bytes(&self)",
        "pub fn to_str(&self)",
        "impl ManjaString",
        "impl ManjaByteRange",
        "pub const fn new(start: u64, end: u64)",
        "impl ManjaLanguageDescriptorV1",
        "impl ManjaPluginDescriptorV1",
        "pub const fn new(",
    ] {
        assert!(
            lib.contains(helper),
            "lib missing generated helper: {helper}"
        );
    }
    assert!(lib.contains("macro_rules! export_plugin_descriptor"));
    assert!(lib.contains("#[unsafe(no_mangle)]"));
    assert!(lib.contains("manja_plugin_descriptor_v1"));
    assert!(lib.contains("$descriptor:path"));
    assert!(lib.contains("$crate::ManjaPluginDescriptorV1"));

    let consts = rendered
        .get("crates/abi/src/consts.rs")
        .expect("generated consts present");
    assert!(consts.contains("use crate::{ManjaStatus, ManjaString, PluginAbi};"));
    assert!(consts.contains("pub const MAJOR: u32 = 1;"));
    assert!(consts.contains("pub const MINOR: u32 = 1;"));
    assert!(consts.contains("pub const ENTRY_SYMBOL: &'static [u8]"));
    assert!(consts.contains("pub const HEADER: &'static str = include_str!("));
    assert!(consts.contains("impl ManjaStatus"));
    assert!(consts.contains("pub const EMPTY_STRING: ManjaString = ManjaString::empty();"));
    assert!(consts.contains("pub const MAX_STRING_BYTES: usize = 16 * 1024 * 1024;"));
    assert!(consts.contains("pub const MAX_ARRAY_ITEMS: usize = 65_536;"));

    let types = rendered
        .get("crates/abi/src/types.rs")
        .expect("generated types present");
    assert!(types.contains("pub struct PluginAbi;"));
    assert!(types.contains("pub struct ManjaStatus;"));
    assert!(types.contains("#[repr(C)]"));
    assert!(types.contains("#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]"));
    assert!(types.contains("pub type ManjaHostLogFn = unsafe extern \"C\" fn("));
    assert!(types.contains("pub struct BracketPairInfo"));
    assert!(types.contains("pub struct PluginDescriptor"));
    assert!(types.contains("pub struct LanguageDescriptor"));
    assert!(types.contains("pub struct SyntaxService"));
    assert!(types.contains("pub struct DocumentService"));
    assert!(types.contains("pub struct ManjaDocumentServiceV1"));
    assert!(types.contains("pub enum AbiError"));
    assert!(types.contains("Invalid {"));
    assert!(types.contains("Size {"));
    assert!(types.contains("Major {"));
    assert!(types.contains("Minor {"));
    assert!(!types.contains("impl "));
    assert!(!types.contains("pub const "));
}

#[test]
fn generated_conversion_module_splits_copy_helpers_validate_and_require() {
    let root = TestDir::workspace_root();
    let generator = Generator::open(&root).expect("open workspace generator");
    let rendered = generator.render().expect("render workspace");
    let convert = rendered
        .get("crates/abi/src/convert.rs")
        .expect("generated conversion module present");

    for marker in [
        "pub struct AbiConvert;",
        "impl AbiError",
        "pub fn status(&self) -> i32",
        "pub fn with_plugin(self, plugin: impl Into<String>) -> Self",
        "pub fn invalid(",
        "pub unsafe fn string(",
        "pub unsafe fn strings(",
        "pub unsafe fn structs<T, R>(",
        "pub fn valid_plugin_id(value: &str) -> bool",
        "pub fn valid_semver(value: &str) -> bool",
        "impl ManjaPluginDescriptorV1",
        "impl ManjaLanguageDescriptorV1",
        "impl ManjaSyntaxServiceV1",
        "impl ManjaDocumentServiceV1",
        "impl ManjaBracketPairV1",
        "pub unsafe fn to_rust",
        "unsafe fn copy_validated(pointer: *const Self)",
        "unsafe fn copy_id(&self) -> Result<String, AbiError>",
        "unsafe fn copy_version(&self) -> Result<String, AbiError>",
        "unsafe fn copy_extensions(&self) -> Result<Vec<String>, AbiError>",
        "unsafe fn copy_brackets(&self) -> Result<Vec<BracketPairInfo>, AbiError>",
        "impl PluginDescriptor",
        "impl LanguageDescriptor",
        "impl SyntaxService",
        "impl DocumentService",
        "impl BracketPairInfo",
        "pub fn validate(&self) -> Result<(), AbiError>",
        "pub fn require(&self) -> Result<(), AbiError>",
        "error.with_plugin(id.clone())",
        "activate function pointer must not be null",
        "grammar ABI version is not supported",
    ] {
        assert!(convert.contains(marker), "convert missing {marker}");
    }
    assert!(!convert.contains("fn validate_id"));
    assert!(!convert.contains("fn require_activate"));
    assert!(!convert.contains("fn validate_plugin"));
    let to_rust_count = convert.matches("pub unsafe fn to_rust").count();
    assert_eq!(to_rust_count, 5);
    let validate_count = convert
        .matches("pub fn validate(&self) -> Result<(), AbiError>")
        .count();
    assert_eq!(validate_count, 5);
    let require_count = convert
        .matches("pub fn require(&self) -> Result<(), AbiError>")
        .count();
    assert_eq!(require_count, 5);
}

#[test]
fn generated_glue_emits_traits_trampolines_and_panic_policies() {
    let root = TestDir::workspace_root();
    let generator = Generator::open(&root).expect("open workspace generator");
    let rendered = generator.render().expect("render workspace");
    let glue = rendered
        .get("crates/abi/src/glue.rs")
        .expect("generated glue present");
    let syntax = rendered
        .get("crates/abi/src/syntaxglue.rs")
        .expect("generated syntax glue present");
    let document = rendered
        .get("crates/abi/src/documentserviceglue.rs")
        .expect("generated document service glue present");

    assert!(glue.contains("pub trait HostHandler"));
    assert!(glue.contains("fn log(&self, level: i32, message: ManjaString);"));
    assert!(glue.contains("pub trait SyntaxServiceHandler"));
    assert!(glue.contains("pub trait DocumentServiceHandler"));
    assert!(glue.contains("pub struct HostGlue<H>"));
    assert!(
        glue.contains("pub struct SyntaxServiceGlue<H>")
            || syntax.contains("pub struct SyntaxServiceGlue<H>")
    );
    assert!(glue.contains("pub use syntaxglue::*;"));
    assert!(glue.contains("#[path = \"syntaxglue.rs\"]"));
    assert!(glue.contains("pub use documentserviceglue::*;"));
    assert!(glue.contains("#[path = \"documentserviceglue.rs\"]"));

    for callback in [
        "trampoline_log",
        "trampoline_register_language",
        "trampoline_register_syntax_service",
        "trampoline_find_language",
        "trampoline_document_length",
        "trampoline_document_read",
        "trampoline_register_document_service",
    ] {
        assert!(glue.contains(callback), "glue missing {callback}");
    }
    for callback in [
        "trampoline_create_session",
        "trampoline_apply_edit",
        "trampoline_highlight",
        "trampoline_destroy_session",
    ] {
        assert!(syntax.contains(callback), "syntax glue missing {callback}");
    }
    for callback in ["trampoline_length", "trampoline_read"] {
        assert!(
            document.contains(callback),
            "document glue missing {callback}"
        );
    }

    assert!(glue.contains("if host.is_null()"));
    assert!(glue.contains("return ManjaStatus::INVALID_ARGUMENT;"));
    assert!(glue.contains("Err(_) => ManjaStatus::INTERNAL"));
    assert!(
        glue.contains("let _ = catch_unwind(AssertUnwindSafe(|| handler.log(level, message)));")
    );
    assert!(glue.contains("pub unsafe fn build(context: *mut c_void)"));
    assert!(glue.contains("pub unsafe fn with_handler(handler: *mut H)"));
    assert!(glue.contains("struct_size: std::mem::size_of::<ManjaHostApiV1>() as u32"));
    assert!(glue.contains("abi_major: PluginAbi::MAJOR"));
    assert!(glue.contains("abi_minor: PluginAbi::MINOR"));
    assert!(glue.contains("host: context"));
    assert!(syntax.contains("if instance.is_null()"));
    assert!(syntax.contains("return ManjaStatus::INVALID_ARGUMENT;"));
    assert!(syntax.contains("Err(_) => ManjaStatus::INTERNAL"));
    assert!(
        syntax.contains(
            "let _ = catch_unwind(AssertUnwindSafe(|| handler.destroy_session(session)));"
        )
    );
    assert!(syntax.contains("pub unsafe fn build(context: *mut c_void)"));
    assert!(syntax.contains("pub unsafe fn with_handler(handler: *mut H)"));
    assert!(syntax.contains("instance: context"));
    assert!(document.contains("if instance.is_null()"));
    assert!(document.contains("return ManjaStatus::INVALID_ARGUMENT;"));
    assert!(document.contains("Err(_) => ManjaStatus::INTERNAL"));
    assert!(document.contains("pub unsafe fn build(context: *mut c_void)"));
    assert!(document.contains("pub unsafe fn with_handler(handler: *mut H)"));
    assert!(document.contains("instance: context"));
}

#[test]
fn generated_tests_live_under_tests_and_cover_abi_capabilities() {
    let root = TestDir::workspace_root();
    let generator = Generator::open(&root).expect("open workspace generator");
    let rendered = generator.render().expect("render workspace");
    let tests = rendered
        .get("crates/abi/tests/contract.rs")
        .expect("generated tests module present");
    assert!(tests.contains("use abi::*;"));
    assert!(!tests.contains("use crate::*;"));
    assert!(tests.contains("abi::export_plugin_descriptor!(DescriptorSource::descriptor);"));
    assert!(tests.contains("struct ExportDescriptor"));
    assert!(tests.contains("static EXPORT_DESCRIPTOR"));

    for test in [
        "fn abi_constants_and_header_match_schema()",
        "fn generated_struct_layouts_preserve_field_order()",
        "fn generated_struct_derives_match_schema()",
        "fn empty_descriptors_carry_current_size_and_version()",
        "fn manja_string_helpers_are_borrowed_and_validate_utf8()",
        "fn manja_byte_range_new_sets_bounds()",
        "fn manja_language_descriptor_empty_initializes_fields()",
        "fn manja_plugin_descriptor_empty_and_new_initialize_fields()",
        "fn host_glue_dispatches_all_callbacks_and_contains_panics()",
        "fn syntax_service_glue_dispatches_all_callbacks_and_contains_panics()",
        "fn document_service_glue_dispatches_all_callbacks_and_contains_panics()",
        "fn export_plugin_descriptor_macro_forwards_symbol()",
    ] {
        assert!(tests.contains(test), "generated test missing {test}");
    }
    let convert_tests = rendered
        .get("crates/abi/tests/contract/convert.rs")
        .expect("generated conversion tests present");
    for test in [
        "fn abi_error_status_and_plugin_context_map_variants()",
        "fn abi_convert_plugin_id_and_semver_rules_match_contract()",
        "fn abi_convert_string_and_array_helpers_enforce_limits_and_errors()",
        "fn bracket_pair_to_rust_and_validate_errors()",
        "fn plugin_to_rust_copies_valid_descriptor()",
        "fn plugin_to_rust_header_errors_map_size_and_versions()",
        "fn plugin_to_rust_validation_and_require_errors_keep_plugin_context()",
        "fn language_to_rust_copies_metadata_and_brackets()",
        "fn language_to_rust_header_errors_map_size_and_versions()",
        "fn language_validate_and_require_cover_every_rule()",
        "fn language_to_rust_copy_errors_cover_strings_arrays_and_grammar()",
        "fn syntax_service_to_rust_copies_callbacks_and_validates_requirements()",
        "fn syntax_service_to_rust_header_and_require_errors()",
        "fn document_service_to_rust_copies_callbacks_and_validates_requirements()",
        "fn document_service_to_rust_header_and_require_errors()",
    ] {
        assert!(convert_tests.contains(test), "convert test missing {test}");
    }

    let host = rendered
        .get("crates/abi/tests/contract/host.rs")
        .expect("generated host helper present");
    for panic_flag in [
        "panic_log",
        "panic_register_language",
        "panic_register_syntax_service",
        "panic_find_language",
        "panic_document_length",
        "panic_document_read",
        "panic_register_document_service",
    ] {
        assert!(
            host.contains(panic_flag),
            "host helper missing {panic_flag}"
        );
    }
    let syntax = rendered
        .get("crates/abi/tests/contract/syntax.rs")
        .expect("generated syntax helper present");
    for panic_flag in [
        "panic_create",
        "panic_apply",
        "panic_highlight",
        "panic_destroy",
    ] {
        assert!(
            syntax.contains(panic_flag),
            "syntax helper missing {panic_flag}"
        );
    }
    let document = rendered
        .get("crates/abi/tests/contract/document.rs")
        .expect("generated document helper present");
    for panic_flag in ["panic_length", "panic_read"] {
        assert!(
            document.contains(panic_flag),
            "document helper missing {panic_flag}"
        );
    }
    let traits = rendered
        .get("crates/abi/tests/contract/traits.rs")
        .expect("generated derive helper present");
    for method in ["copy", "clone", "debug", "default", "eq", "partial_eq"] {
        assert!(traits.contains(method), "derive checks missing {method}");
    }

    assert!(rendered.contains_key("crates/abi/tests/contract.rs"));
    assert!(rendered.contains_key("crates/abi/tests/contract/convert.rs"));
    assert!(!rendered.contains_key("crates/abi/src/tests.rs"));
    assert!(!rendered.contains_key("crates/abi/tests/contract/types.rs"));
    for path in rendered.keys() {
        if path.ends_with(".rs") {
            assert!(
                !path.contains("/src/tests/"),
                "generated test module must not live under src: {path}"
            );
        }
    }

    for (path, contents) in &rendered {
        if path.ends_with(".rs") {
            syn::parse_file(contents)
                .unwrap_or_else(|error| panic!("{path} is not valid formatted Rust: {error}"));
        }
    }
}

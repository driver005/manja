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
    assert!(lib.contains("mod service;"));
    assert!(lib.contains("pub use service::*;"));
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
    assert!(types.contains("pub struct LanguageService"));
    assert!(types.contains("pub struct ManjaLanguageServiceV1"));
    assert!(types.contains("pub struct ManjaLanguageCatalogV1"));
    assert!(types.contains("pub struct ManjaDocumentServiceV1"));
    assert!(types.contains("pub trait ServiceVtable"));
    assert!(types.contains("const MULTIPLE: bool;"));
    assert!(types.contains("pub enum LanguageCall"));
    assert!(types.contains("pub enum LanguageReply"));
    assert!(types.contains("Descriptor(*const ManjaLanguageDescriptorV1)"));
    assert!(types.contains("pub enum AbiError"));
    assert!(types.contains("Invalid {"));
    assert!(types.contains("Size {"));
    assert!(types.contains("Major {"));
    assert!(types.contains("Minor {"));
    assert!(types.contains("use macros::{Require, Validate};"));
    assert!(types.contains("#[validate("));
    assert!(types.contains("#[require("));
    assert_eq!(types.matches("Validate, Require)]").count(), 6);
    assert!(types.contains("activate function pointer must not be null"));
    assert!(types.contains("grammar ABI version is not supported"));
    assert!(types.contains("plugin = \"self.id.clone()\""));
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
        "impl ManjaLanguageServiceV1",
        "impl ManjaBracketPairV1",
        "pub unsafe fn to_rust",
        "unsafe fn copy_validated(pointer: *const Self)",
        "unsafe fn copy_id(&self) -> Result<String, AbiError>",
        "unsafe fn copy_version(&self) -> Result<String, AbiError>",
        "unsafe fn copy_extensions(&self) -> Result<Vec<String>, AbiError>",
        "unsafe fn copy_brackets(&self) -> Result<Vec<BracketPairInfo>, AbiError>",
        "value.validate()?;",
        "value.require()?;",
        "error.with_plugin(id.clone())",
        "impl ServiceVtable for LanguageService",
        "const MULTIPLE: bool = true;",
        "const MULTIPLE: bool = false;",
        "let mut out_value: *const ManjaLanguageDescriptorV1 = std::ptr::null();",
        "Ok(LanguageReply::Descriptor(out_value))",
    ] {
        assert!(convert.contains(marker), "convert missing {marker}");
    }
    assert!(!convert.contains("fn validate_id"));
    assert!(!convert.contains("fn require_activate"));
    assert!(!convert.contains("fn validate_plugin"));
    assert!(!convert.contains("impl PluginDescriptor"));
    assert!(!convert.contains("impl LanguageDescriptor"));
    assert!(!convert.contains("impl SyntaxService"));
    assert!(!convert.contains("impl DocumentService"));
    assert!(!convert.contains("impl LanguageService"));
    assert!(!convert.contains("impl BracketPairInfo"));
    assert!(!convert.contains("pub fn validate(&self)"));
    assert!(!convert.contains("pub fn require(&self)"));
    let to_rust_count = convert.matches("pub unsafe fn to_rust").count();
    assert_eq!(to_rust_count, 6);
}

#[test]
fn generated_service_module_exposes_generic_handle_contract() {
    let root = TestDir::workspace_root();
    let generator = Generator::open(&root).expect("open workspace generator");
    let rendered = generator.render().expect("render workspace");
    let service = rendered
        .get("crates/abi/src/service.rs")
        .expect("generated service module present");
    for marker in [
        "use std::any::TypeId;",
        "use std::marker::PhantomData;",
        "use std::sync::Arc;",
        "pub trait ServiceEntrySource: Send + Sync",
        "fn plugin_id(&self) -> &str;",
        "fn is_active(&self) -> bool;",
        "fn host_api(&self) -> *const ManjaHostApiV1;",
        "fn vtable_ptr(&self, type_id: TypeId) -> Option<*const ()>;",
        "pub trait ServiceErrorFactory: Sized",
        "fn service_inactive() -> Self;",
        "fn service_type_mismatch() -> Self;",
        "fn service_status(plugin_id: &str, status: i32) -> Self;",
        "pub struct PluginService<S: ServiceVtable + 'static, E: ServiceErrorFactory>",
        "impl<S: ServiceVtable + 'static, E: ServiceErrorFactory> Clone for PluginService<S, E>",
        "pub fn new(entry: Arc<dyn ServiceEntrySource>) -> Self",
        "pub fn destroy(self)",
        "pub fn plugin_id(&self) -> &str",
        "pub fn is_available(&self) -> bool",
        "pub fn compute(&self, call: S::Call) -> Result<S::Reply, E>",
        "self.entry.vtable_ptr(TypeId::of::<S>())",
        "E::service_inactive()",
        "E::service_type_mismatch()",
        "E::service_status(self.entry.plugin_id(), status)",
        "// SAFETY: the entry source keeps the host API/context alive; the pointer is",
        "valid after the type_id match and was validated at registration.",
    ] {
        assert!(
            service.contains(marker),
            "service module missing expected contract text: {marker}"
        );
    }
    assert!(!service.contains("pub enum "));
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
    let language = rendered
        .get("crates/abi/src/languageserviceglue.rs")
        .expect("generated language service glue present");

    assert!(glue.contains("pub trait HostHandler"));
    assert!(glue.contains("fn log(&self, level: i32, message: ManjaString);"));
    assert!(glue.contains(
        "fn register_language_service(&self, service: *const ManjaLanguageServiceV1) -> i32;"
    ));
    assert!(glue.contains("pub trait SyntaxServiceHandler"));
    assert!(glue.contains("pub trait DocumentServiceHandler"));
    assert!(glue.contains("pub trait LanguageServiceHandler"));
    assert!(glue.contains("pub struct HostGlue<H>"));
    assert!(
        glue.contains("pub struct SyntaxServiceGlue<H>")
            || syntax.contains("pub struct SyntaxServiceGlue<H>")
    );
    assert!(glue.contains("pub use syntaxglue::*;"));
    assert!(glue.contains("#[path = \"syntaxglue.rs\"]"));
    assert!(glue.contains("pub use documentserviceglue::*;"));
    assert!(glue.contains("#[path = \"documentserviceglue.rs\"]"));
    assert!(glue.contains("pub use languageserviceglue::*;"));
    assert!(glue.contains("#[path = \"languageserviceglue.rs\"]"));

    for callback in [
        "trampoline_log",
        "trampoline_register_syntax_service",
        "trampoline_document_length",
        "trampoline_document_read",
        "trampoline_register_document_service",
        "trampoline_register_language_service",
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
    assert!(language.contains("pub struct LanguageServiceGlue<H>"));
    assert!(language.contains("trampoline_descriptor"));
    assert!(language.contains("if instance.is_null()"));
    assert!(language.contains("return ManjaStatus::INVALID_ARGUMENT;"));
    assert!(language.contains("Err(_) => ManjaStatus::INTERNAL"));
    assert!(language.contains("pub unsafe fn build(context: *mut c_void)"));
    assert!(language.contains("pub unsafe fn with_handler(handler: *mut H)"));
    assert!(language.contains("instance: context"));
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
        "fn language_service_glue_dispatches_descriptor_and_contains_panics()",
        "fn language_catalog_round_trips_through_syntax_create_session()",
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
        "fn language_service_to_rust_copies_callback_and_validates_requirement()",
        "fn language_service_to_rust_header_and_require_errors()",
    ] {
        assert!(convert_tests.contains(test), "convert test missing {test}");
    }

    let host = rendered
        .get("crates/abi/tests/contract/host.rs")
        .expect("generated host helper present");
    for panic_flag in [
        "panic_log",
        "panic_register_syntax_service",
        "panic_document_length",
        "panic_document_read",
        "panic_register_document_service",
        "panic_register_language_service",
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
    let language = rendered
        .get("crates/abi/tests/contract/language.rs")
        .expect("generated language helper present");
    for marker in [
        "struct TestLanguage",
        "descriptor_calls",
        "panic_descriptor",
        "impl LanguageServiceHandler for TestLanguage",
    ] {
        assert!(
            language.contains(marker),
            "language helper missing {marker}"
        );
    }
    let traits = rendered
        .get("crates/abi/tests/contract/traits.rs")
        .expect("generated derive helper present");
    for method in ["copy", "clone", "debug", "default", "eq", "partial_eq"] {
        assert!(traits.contains(method), "derive checks missing {method}");
    }
    let service = rendered
        .get("crates/abi/tests/contract/service.rs")
        .expect("generated service tests present");
    for test in [
        "fn manja_session_alias_preserves_u64_handle_layout()",
        "fn plugin_service_clone_destroy_and_entry_lifetime()",
        "fn plugin_service_dispatches_and_maps_errors()",
        "fn service_vtable_multiple_flags_match_schema()",
        "fn language_service_compute_dispatches_descriptor_reply()",
        "fn syntax_service_compute_dispatches_every_call_and_reply()",
        "fn syntax_service_compute_handles_missing_callbacks_errors_and_host()",
        "fn document_service_compute_dispatches_every_call_and_limits()",
    ] {
        assert!(service.contains(test), "service test missing {test}");
    }
    assert!(service.contains("struct TestServiceEntry"));
    assert!(service.contains("enum TestServiceError"));
    assert!(service.contains("impl ServiceEntrySource for TestServiceEntry"));
    assert!(service.contains("impl ServiceErrorFactory for TestServiceError"));
    assert!(service.contains("impl ServiceVtable for TestServiceEntry"));
    assert!(service.contains("PluginService::<TestServiceEntry, TestServiceError>"));
    assert!(service.contains("TestServiceError::Inactive"));
    assert!(service.contains("TestServiceError::TypeMismatch"));
    assert!(service.contains("TestServiceError::Status"));
    assert!(service.contains("SyntaxCall::CreateSession"));
    assert!(service.contains("DocumentCall::Read"));
    assert!(service.contains("MAX_STRING_BYTES + 1"));

    let types = rendered
        .get("crates/abi/src/types.rs")
        .expect("generated types present");
    assert!(types.contains("pub trait ServiceVtable"));
    assert!(types.contains("const MULTIPLE: bool;"));
    assert!(types.contains("pub enum SyntaxCall"));
    assert!(types.contains("pub enum SyntaxReply"));
    assert!(types.contains("pub enum DocumentCall"));
    assert!(types.contains("pub enum DocumentReply"));
    assert!(types.contains("pub enum LanguageCall"));
    assert!(types.contains("pub enum LanguageReply"));
    assert!(types.contains("pub type ManjaSession = u64;"));
    assert!(types.contains("catalog: ManjaLanguageCatalogV1"));
    let convert = rendered
        .get("crates/abi/src/convert.rs")
        .expect("generated convert present");
    assert!(convert.contains("impl ServiceVtable for SyntaxService"));
    assert!(convert.contains("impl ServiceVtable for DocumentService"));
    assert!(convert.contains("impl ServiceVtable for LanguageService"));
    assert!(convert.contains("const MULTIPLE: bool = true;"));
    assert!(convert.contains("const MULTIPLE: bool = false;"));
    assert!(
        convert.contains("let mut out_value: *const ManjaLanguageDescriptorV1 = std::ptr::null();")
    );
    assert!(convert.contains("ManjaStatus::INVALID_ARGUMENT"));
    assert!(convert.contains("ManjaStatus::LIMIT"));
    assert!(convert.contains("written.min("));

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

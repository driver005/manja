use std::mem::size_of;

use abi::{
    ManjaBracketPairV1, ManjaHostApiV1, ManjaPluginDescriptorV1, ManjaStatus, ManjaString,
    PluginAbi,
};

use crate::factory::DescriptorFactory;
use crate::plugin::LanguagePlugin;
use crate::source::QuerySource;

struct FactoryCallbacks;

impl FactoryCallbacks {
    unsafe extern "C" fn activate(_host: *const ManjaHostApiV1) -> i32 {
        ManjaStatus::OK
    }
}

const EMPTY_NUMBERS: &[u8] = &[];
const NUMBERS: &[u8] = &[1, 2, 3];
const EMPTY_BRACKETS: &[ManjaBracketPairV1] = &[];
const BRACKETS: &[ManjaBracketPairV1] = &[ManjaBracketPairV1 {
    open: ManjaString::from_bytes(b"("),
    close: ManjaString::from_bytes(b")"),
}];

#[test]
fn text_and_optional_text_build_utf8_strings() {
    let text = DescriptorFactory::text("hello \u{2603}");
    assert_eq!(text.to_str(), Some("hello \u{2603}"));
    assert_eq!(text.as_bytes(), "hello \u{2603}".as_bytes());
    assert_eq!(DescriptorFactory::text("").as_bytes(), b"");
    let some = DescriptorFactory::optional_text(Some("line comment"));
    assert_eq!(some.to_str(), Some("line comment"));
    let none = DescriptorFactory::optional_text(None);
    assert_eq!(none.to_str(), Some(""));
    assert!(none.as_bytes().is_empty());
}

#[test]
fn query_text_extracts_query_body_or_empty_string() {
    let source = QuerySource::mit(
        "(identifier) @variable",
        "https://example.invalid/upstream",
        "crate 1.0.0",
        "0123456789012345678901234567890123456789",
        "queries/highlights.scm",
        "assets/licenses/test.LICENSE",
    );
    let text = DescriptorFactory::query_text(Some(source));
    assert_eq!(text.to_str(), Some("(identifier) @variable"));
    let none = DescriptorFactory::query_text(None);
    assert_eq!(none.to_str(), Some(""));
    assert!(none.as_bytes().is_empty());
}

#[test]
fn array_pointer_is_null_for_empty_and_preserves_nonempty_pointers() {
    assert!(DescriptorFactory::array_pointer(EMPTY_NUMBERS).is_null());
    assert!(DescriptorFactory::array_pointer(EMPTY_BRACKETS).is_null());
    assert_eq!(DescriptorFactory::array_pointer(NUMBERS), NUMBERS.as_ptr());
    assert_eq!(
        DescriptorFactory::array_pointer(BRACKETS),
        BRACKETS.as_ptr()
    );
}

#[test]
fn plugin_factory_sets_version_callbacks_and_layout() {
    let descriptor = DescriptorFactory::plugin("demo.plugin", "1.2.3", FactoryCallbacks::activate);
    assert_eq!(
        descriptor.struct_size as usize,
        size_of::<ManjaPluginDescriptorV1>()
    );
    assert_eq!(descriptor.abi_major, PluginAbi::MAJOR);
    assert_eq!(descriptor.abi_minor, PluginAbi::MINOR);
    assert_eq!(descriptor.plugin_id.to_str(), Some("demo.plugin"));
    assert_eq!(descriptor.version.to_str(), Some("1.2.3"));
    let activate = descriptor.activate.expect("activate callback");
    let deactivate = descriptor.deactivate.expect("deactivate callback");
    let expected_activate: unsafe extern "C" fn(*const ManjaHostApiV1) -> i32 =
        FactoryCallbacks::activate;
    let expected_deactivate: unsafe extern "C" fn() -> i32 = LanguagePlugin::deactivate;
    assert!(std::ptr::fn_addr_eq(activate, expected_activate));
    assert!(std::ptr::fn_addr_eq(deactivate, expected_deactivate));
    // SAFETY: the callbacks are the functions compared above; null is ignored.
    assert_eq!(unsafe { activate(std::ptr::null()) }, ManjaStatus::OK);
    // SAFETY: deactivate owns no state and always returns OK.
    assert_eq!(unsafe { deactivate() }, ManjaStatus::OK);
}

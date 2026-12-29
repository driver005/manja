use std::mem::size_of;
use std::ptr;

use abi::{
    ManjaHighlightSinkV1, ManjaHostApiV1, ManjaLanguageDescriptorV1, ManjaPluginDescriptorV1,
    ManjaStatus, ManjaSyntaxServiceV1, ManjaSyntaxSession, PluginAbi,
};
use syntax::{SyntaxPlugin, manja_plugin_descriptor_v1};

struct HostFixture {
    api: ManjaHostApiV1,
}

impl HostFixture {
    fn valid() -> Self {
        Self {
            api: ManjaHostApiV1 {
                struct_size: size_of::<ManjaHostApiV1>() as u32,
                abi_major: PluginAbi::MAJOR,
                abi_minor: PluginAbi::MINOR,
                host: ptr::null_mut(),
                log: None,
                register_language: None,
                register_syntax_service: Some(Self::register_syntax_service),
                find_language: Some(Self::find_language),
                document_length: Some(Self::document_length),
                document_read: Some(Self::document_read),
                register_document_service: None,
            },
        }
    }

    fn activate(&self) -> i32 {
        let activate = SyntaxPlugin::descriptor()
            .activate
            .expect("activate callback");
        // SAFETY: `self.api` is a valid host table for the duration of the call.
        unsafe { activate(&self.api) }
    }

    fn activate_null(&self) -> i32 {
        let activate = SyntaxPlugin::descriptor()
            .activate
            .expect("activate callback");
        // SAFETY: null is intentionally invalid.
        unsafe { activate(ptr::null()) }
    }

    unsafe extern "C" fn register_syntax_service(
        _host: *mut std::ffi::c_void,
        _service: *const ManjaSyntaxServiceV1,
    ) -> i32 {
        ManjaStatus::OK
    }

    unsafe extern "C" fn find_language(
        _host: *mut std::ffi::c_void,
        _language_id: abi::ManjaString,
        _out_language: *mut *const ManjaLanguageDescriptorV1,
    ) -> i32 {
        ManjaStatus::NOT_FOUND
    }

    unsafe extern "C" fn document_length(
        _host: *mut std::ffi::c_void,
        _document: u64,
        _version: u64,
        _out_length: *mut u64,
    ) -> i32 {
        ManjaStatus::NOT_FOUND
    }

    unsafe extern "C" fn document_read(
        _host: *mut std::ffi::c_void,
        _document: u64,
        _version: u64,
        _offset: u64,
        _buffer: *mut u8,
        _capacity: usize,
        _out_written: *mut usize,
    ) -> i32 {
        ManjaStatus::NOT_FOUND
    }
}

#[test]
fn descriptor_metadata_and_exported_symbol_are_valid() {
    // SAFETY: the generated export returns a pointer to a static descriptor.
    let exported = unsafe { manja_plugin_descriptor_v1() };
    assert!(!exported.is_null());
    // SAFETY: exported points to the static descriptor owned by the plugin.
    let descriptor: &ManjaPluginDescriptorV1 = unsafe { &*exported };
    assert_eq!(
        exported,
        SyntaxPlugin::descriptor() as *const ManjaPluginDescriptorV1
    );
    assert_eq!(
        SyntaxPlugin::descriptor() as *const ManjaPluginDescriptorV1,
        SyntaxPlugin::descriptor() as *const ManjaPluginDescriptorV1
    );
    assert_eq!(
        descriptor.struct_size as usize,
        size_of::<ManjaPluginDescriptorV1>()
    );
    assert_eq!(descriptor.abi_major, PluginAbi::MAJOR);
    assert_eq!(descriptor.abi_minor, PluginAbi::MINOR);
    assert_eq!(descriptor.plugin_id.to_str(), Some("syntax.tree-sitter"));
    assert_eq!(descriptor.plugin_id.to_str(), Some(SyntaxPlugin::ID));
    assert!(descriptor.plugin_id.len > 0);
    assert_eq!(descriptor.version.to_str(), Some(env!("CARGO_PKG_VERSION")));
    assert!(!descriptor.version.as_bytes().is_empty());
    assert!(descriptor.activate.is_some());
    assert!(descriptor.deactivate.is_some());
}

#[test]
fn activation_rejects_null_and_malformed_host_tables() {
    let fixture = HostFixture::valid();
    assert_eq!(fixture.activate_null(), ManjaStatus::INVALID_ARGUMENT);

    let mut tiny = HostFixture::valid();
    tiny.api.struct_size = 4;
    assert_eq!(tiny.activate(), ManjaStatus::INVALID_ARGUMENT);

    let mut wrong_abi = HostFixture::valid();
    wrong_abi.api.abi_major = PluginAbi::MAJOR + 1;
    assert_eq!(wrong_abi.activate(), ManjaStatus::ABI_MISMATCH);

    let mut no_register = HostFixture::valid();
    no_register.api.register_syntax_service = None;
    assert_eq!(no_register.activate(), ManjaStatus::INVALID_ARGUMENT);

    let mut no_find = HostFixture::valid();
    no_find.api.find_language = None;
    assert_eq!(no_find.activate(), ManjaStatus::INVALID_ARGUMENT);

    let mut no_length = HostFixture::valid();
    no_length.api.document_length = None;
    assert_eq!(no_length.activate(), ManjaStatus::INVALID_ARGUMENT);

    let mut no_read = HostFixture::valid();
    no_read.api.document_read = None;
    assert_eq!(no_read.activate(), ManjaStatus::INVALID_ARGUMENT);
}

#[test]
fn descriptor_types_are_complete() {
    let _ = size_of::<ManjaSyntaxServiceV1>();
    let _ = size_of::<ManjaHighlightSinkV1>();
    let _: Option<ManjaSyntaxSession> = None;
}

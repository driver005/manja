#![allow(non_camel_case_types)]

use std::ffi::{c_char, c_void};
use std::mem;
use std::ptr;

#[repr(C)]
struct ManjaString {
    data: *const c_char,
    len: usize,
}

// SAFETY: fixture strings point to immutable static byte arrays.
unsafe impl Sync for ManjaString {}

impl ManjaString {
    const fn from_bytes(value: &[u8]) -> Self {
        Self {
            data: value.as_ptr().cast::<c_char>(),
            len: value.len(),
        }
    }
}



type LogFn = unsafe extern "C" fn(*mut c_void, i32, ManjaString);
type RegisterLanguageFn = unsafe extern "C" fn(
    *mut c_void,
    *const ManjaLanguageDescriptorV1,
) -> i32;
type RegisterServiceFn = unsafe extern "C" fn(*mut c_void, *const c_void) -> i32;
type FindLanguageFn = unsafe extern "C" fn(
    *mut c_void,
    ManjaString,
    *mut *const ManjaLanguageDescriptorV1,
) -> i32;
type DocumentLengthFn = unsafe extern "C" fn(*mut c_void, u64, u64, *mut u64) -> i32;
type DocumentReadFn = unsafe extern "C" fn(
    *mut c_void,
    u64,
    u64,
    u64,
    *mut u8,
    usize,
    *mut usize,
) -> i32;



static EXTENSIONS: [ManjaString; 1] = [ManjaString::from_bytes(b"rfix")];
static FILENAMES: [ManjaString; 1] = [ManjaString::from_bytes(b"RustFixtureFile")];
static BRACKETS: [ManjaBracketPairV1; 1] = [ManjaBracketPairV1 {
    open: ManjaString::from_bytes(b"("),
    close: ManjaString::from_bytes(b")"),
}];
static GRAMMAR_MARKER: u8 = 15;



static PLUGIN_DESCRIPTOR: ManjaPluginDescriptorV1 = ManjaPluginDescriptorV1 {
    struct_size: mem::size_of::<ManjaPluginDescriptorV1>() as u32,
    abi_major: 1,
    abi_minor: 0,
    plugin_id: ManjaString::from_bytes(b"rust_fixture"),
    version: ManjaString::from_bytes(b"1.0.0"),
    activate: Some(RustFixture::activate),
    deactivate: Some(RustFixture::deactivate),
};

#[unsafe(no_mangle)]
pub unsafe extern "C" fn manja_plugin_descriptor_v1() -> *const ManjaPluginDescriptorV1 {
    &PLUGIN_DESCRIPTOR
}

use manja_bracket_pair_v1::ManjaBracketPairV1;
#[path = "rust_plugin/manja_bracket_pair_v1.rs"]
mod manja_bracket_pair_v1;
use manja_language_descriptor_v1::ManjaLanguageDescriptorV1;
#[path = "rust_plugin/manja_language_descriptor_v1.rs"]
mod manja_language_descriptor_v1;
use manja_host_api_v1::ManjaHostApiV1;
#[path = "rust_plugin/manja_host_api_v1.rs"]
mod manja_host_api_v1;
use manja_plugin_descriptor_v1::ManjaPluginDescriptorV1;
#[path = "rust_plugin/manja_plugin_descriptor_v1.rs"]
mod manja_plugin_descriptor_v1;
use rust_fixture::RustFixture;
#[path = "rust_plugin/rust_fixture.rs"]
mod rust_fixture;

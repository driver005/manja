#![allow(non_camel_case_types)]

use std::ffi::{c_char, c_void};
use std::mem;
use std::ptr;

use types::{
    ManjaBracketPairV1, ManjaHostApiV1, ManjaLanguageDescriptorV1, ManjaLanguageServiceV1,
    ManjaPluginDescriptorV1,
};
#[path = "plugin/types.rs"]
mod types;
use fixture::RustFixture;
#[path = "plugin/fixture.rs"]
mod fixture;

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
type RegisterServiceFn = unsafe extern "C" fn(*mut c_void, *const c_void) -> i32;
type LanguageDescriptorFn = unsafe extern "C" fn(
    *mut c_void,
    *mut *const ManjaLanguageDescriptorV1,
) -> i32;
type RegisterLanguageServiceFn =
    unsafe extern "C" fn(*mut c_void, *const ManjaLanguageServiceV1) -> i32;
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

static LANGUAGE_DESCRIPTOR: ManjaLanguageDescriptorV1 = ManjaLanguageDescriptorV1 {
    struct_size: mem::size_of::<ManjaLanguageDescriptorV1>() as u32,
    abi_major: 1,
    abi_minor: 1,
    id: ManjaString::from_bytes(b"rust_fixture"),
    display_name: ManjaString::from_bytes(b"Rust Fixture"),
    extensions: EXTENSIONS.as_ptr(),
    extension_count: EXTENSIONS.len(),
    filenames: FILENAMES.as_ptr(),
    filename_count: FILENAMES.len(),
    line_comment: ManjaString::from_bytes(b"//"),
    block_comment_start: ManjaString::from_bytes(b"/*"),
    block_comment_end: ManjaString::from_bytes(b"*/"),
    brackets: BRACKETS.as_ptr(),
    bracket_count: BRACKETS.len(),
    highlights_query: ManjaString::from_bytes(b"(identifier) @variable.rust"),
    injections_query: ManjaString::from_bytes(b""),
    locals_query: ManjaString::from_bytes(b""),
    tags_query: ManjaString::from_bytes(b""),
    grammar_abi_version: 15,
    get_grammar: Some(RustFixture::get_grammar),
};

static PLUGIN_DESCRIPTOR: ManjaPluginDescriptorV1 = ManjaPluginDescriptorV1 {
    struct_size: mem::size_of::<ManjaPluginDescriptorV1>() as u32,
    abi_major: 1,
    abi_minor: 1,
    plugin_id: ManjaString::from_bytes(b"rust_fixture"),
    version: ManjaString::from_bytes(b"1.0.0"),
    activate: Some(RustFixture::activate),
    deactivate: Some(RustFixture::deactivate),
};

#[unsafe(no_mangle)]
pub unsafe extern "C" fn manja_plugin_descriptor_v1() -> *const ManjaPluginDescriptorV1 {
    &PLUGIN_DESCRIPTOR
}

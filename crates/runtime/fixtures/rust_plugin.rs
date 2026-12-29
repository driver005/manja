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

#[repr(C)]
struct ManjaBracketPairV1 {
    open: ManjaString,
    close: ManjaString,
}

#[repr(C)]
struct ManjaLanguageDescriptorV1 {
    struct_size: u32,
    abi_major: u32,
    abi_minor: u32,
    id: ManjaString,
    display_name: ManjaString,
    extensions: *const ManjaString,
    extension_count: usize,
    filenames: *const ManjaString,
    filename_count: usize,
    line_comment: ManjaString,
    block_comment_start: ManjaString,
    block_comment_end: ManjaString,
    brackets: *const ManjaBracketPairV1,
    bracket_count: usize,
    highlights_query: ManjaString,
    injections_query: ManjaString,
    locals_query: ManjaString,
    tags_query: ManjaString,
    grammar_abi_version: u32,
    get_grammar: Option<unsafe extern "C" fn() -> *const c_void>,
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

#[repr(C)]
struct ManjaHostApiV1 {
    struct_size: u32,
    abi_major: u32,
    abi_minor: u32,
    host: *mut c_void,
    log: Option<LogFn>,
    register_language: Option<RegisterLanguageFn>,
    register_syntax_service: Option<RegisterServiceFn>,
    find_language: Option<FindLanguageFn>,
    document_length: Option<DocumentLengthFn>,
    document_read: Option<DocumentReadFn>,
}

#[repr(C)]
struct ManjaPluginDescriptorV1 {
    struct_size: u32,
    abi_major: u32,
    abi_minor: u32,
    plugin_id: ManjaString,
    version: ManjaString,
    activate: Option<unsafe extern "C" fn(*const ManjaHostApiV1) -> i32>,
    deactivate: Option<unsafe extern "C" fn() -> i32>,
}

static EXTENSIONS: [ManjaString; 1] = [ManjaString::from_bytes(b"rfix")];
static FILENAMES: [ManjaString; 1] = [ManjaString::from_bytes(b"RustFixtureFile")];
static BRACKETS: [ManjaBracketPairV1; 1] = [ManjaBracketPairV1 {
    open: ManjaString::from_bytes(b"("),
    close: ManjaString::from_bytes(b")"),
}];
static GRAMMAR_MARKER: u8 = 15;

struct RustFixture;

impl RustFixture {
    unsafe extern "C" fn get_grammar() -> *const c_void {
        &GRAMMAR_MARKER as *const u8 as *const c_void
    }

    unsafe extern "C" fn activate(host: *const ManjaHostApiV1) -> i32 {
        if host.is_null() {
            return -1;
        }
        let api = unsafe { &*host };
        let Some(log) = api.log else {
            return -1;
        };
        let Some(register_language) = api.register_language else {
            return -1;
        };
        let Some(find_language) = api.find_language else {
            return -1;
        };
        let Some(document_length) = api.document_length else {
            return -1;
        };
        let Some(document_read) = api.document_read else {
            return -1;
        };
        unsafe {
            log(
                api.host,
                1,
                ManjaString::from_bytes(b"rust fixture activate"),
            );
        }
        let language = ManjaLanguageDescriptorV1 {
            struct_size: mem::size_of::<ManjaLanguageDescriptorV1>() as u32,
            abi_major: 1,
            abi_minor: 0,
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
            get_grammar: Some(Self::get_grammar),
        };
        let status = unsafe { register_language(api.host, &language) };
        if status != 0 {
            return status;
        }
        let mut found: *const ManjaLanguageDescriptorV1 = ptr::null();
        let status = unsafe {
            find_language(
                api.host,
                ManjaString::from_bytes(b"rust_fixture"),
                &mut found,
            )
        };
        if status != 0 || found.is_null() {
            return -8;
        }
        let mut length = 0_u64;
        let status = unsafe { document_length(api.host, 99, 4, &mut length) };
        if status != 0 || length != 5 {
            unsafe {
                log(
                    api.host,
                    2,
                    ManjaString::from_bytes(b"rust fixture document length failed"),
                );
            }
            return -9;
        }
        let mut buffer = [0_u8; 16];
        let mut written = 0_usize;
        let status = unsafe {
            document_read(
                api.host,
                99,
                4,
                0,
                buffer.as_mut_ptr(),
                buffer.len(),
                &mut written,
            )
        };
        if status != 0 || written != 5 || &buffer[..5] != b"hello" {
            unsafe {
                log(
                    api.host,
                    2,
                    ManjaString::from_bytes(b"rust fixture document read failed"),
                );
            }
            return -9;
        }
        unsafe {
            log(
                api.host,
                1,
                ManjaString::from_bytes(b"rust fixture document read ok"),
            );
        }
        0
    }

    unsafe extern "C" fn deactivate() -> i32 {
        0
    }
}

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

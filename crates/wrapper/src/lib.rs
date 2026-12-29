//! Rust definitions for the Manja C plugin ABI.
//!
//! `include/manja/plugin.h` is the canonical contract for every language.
//! This crate mirrors its layouts and exposes the function-pointer types used
//! by the host runtime and Rust plugins. No runtime logic lives here.
//!
//! C ABI names intentionally keep their C spelling so that bindings and
//! `include/manja/plugin.h` can be compared directly.

#![allow(non_camel_case_types)]

use std::ffi::{c_char, c_void};

/// ABI-wide constants mirrored from `include/manja/plugin.h`.
pub struct PluginAbi;

impl PluginAbi {
    /// Major ABI version. Incompatible changes increment this.
    pub const MAJOR: u32 = 1;
    /// Minor ABI version. Append-only changes increment this.
    pub const MINOR: u32 = 0;
    /// Exported symbol every dynamic plugin provides.
    pub const ENTRY_SYMBOL: &'static [u8] = b"manja_plugin_descriptor_v1\0";
    /// Tree-sitter language ABI accepted by the host.
    pub const GRAMMAR_ABI_VERSION: u32 = 15;
    /// Canonical C header text, included so the crate and header stay coupled.
    pub const HEADER: &'static str = include_str!("../../../include/manja/plugin.h");
}

/// Status and error codes from `include/manja/plugin.h`.
pub struct ManjaStatus;

impl ManjaStatus {
    /// Success.
    pub const OK: i32 = 0;
    /// Invalid argument or malformed descriptor.
    pub const INVALID_ARGUMENT: i32 = -1;
    /// Call made in an invalid lifecycle state.
    pub const INVALID_STATE: i32 = -2;
    /// Requested operation is unsupported.
    pub const UNSUPPORTED: i32 = -3;
    /// ABI, grammar, or layout version mismatch.
    pub const ABI_MISMATCH: i32 = -4;
    /// Named item was not found.
    pub const NOT_FOUND: i32 = -5;
    /// Registration already exists.
    pub const ALREADY_EXISTS: i32 = -6;
    /// Capacity or size limit exceeded.
    pub const LIMIT: i32 = -7;
    /// Host-side internal failure.
    pub const INTERNAL: i32 = -8;
    /// Plugin-side failure.
    pub const PLUGIN: i32 = -9;
}

/// Borrowed UTF-8 bytes. Not NUL-terminated. A null pointer is permitted only
/// when `len == 0`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ManjaString {
    /// Pointer to borrowed bytes.
    pub data: *const c_char,
    /// Byte length.
    pub len: usize,
}

impl ManjaString {
    /// Empty borrowed string.
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            data: std::ptr::null(),
            len: 0,
        }
    }

    /// Borrows bytes from a Rust string for the duration of an FFI call.
    #[must_use]
    pub fn from_text(value: &str) -> Self {
        Self {
            data: value.as_ptr().cast::<c_char>(),
            len: value.len(),
        }
    }

    /// Borrows raw bytes for the duration of an FFI call.
    #[must_use]
    pub const fn from_bytes(value: &[u8]) -> Self {
        Self {
            data: value.as_ptr().cast::<c_char>(),
            len: value.len(),
        }
    }

    /// Returns the borrowed byte slice. A null pointer with nonzero length is
    /// treated as empty; callers validate descriptors before trusting them.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        if self.len == 0 || self.data.is_null() {
            return &[];
        }
        // SAFETY: callers of the C ABI guarantee a valid pointer and length for
        // the duration of the call; wrapper methods only borrow caller data.
        unsafe { std::slice::from_raw_parts(self.data.cast::<u8>(), self.len) }
    }

    /// Returns borrowed UTF-8 when the bytes are valid UTF-8.
    #[must_use]
    pub fn to_str(&self) -> Option<&str> {
        std::str::from_utf8(self.as_bytes()).ok()
    }
}

/// A borrowed UTF-8 string with a NULL pointer and zero length.
pub const EMPTY_STRING: ManjaString = ManjaString::empty();

/// Half-open byte range in a document snapshot.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ManjaByteRange {
    /// Inclusive start byte.
    pub start: u64,
    /// Exclusive end byte.
    pub end: u64,
}

impl ManjaByteRange {
    /// Creates a half-open byte range.
    #[must_use]
    pub const fn new(start: u64, end: u64) -> Self {
        Self { start, end }
    }
}

/// Pair of bracket delimiters.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ManjaBracketPairV1 {
    /// Opening delimiter.
    pub open: ManjaString,
    /// Closing delimiter.
    pub close: ManjaString,
}

/// Language contribution registered by a language plugin.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ManjaLanguageDescriptorV1 {
    /// Size of this struct in bytes.
    pub struct_size: u32,
    /// ABI major version.
    pub abi_major: u32,
    /// ABI minor version.
    pub abi_minor: u32,
    /// Stable language identifier.
    pub id: ManjaString,
    /// Human-readable language name.
    pub display_name: ManjaString,
    /// File extensions without a leading dot.
    pub extensions: *const ManjaString,
    /// Number of extensions.
    pub extension_count: usize,
    /// Exact file names.
    pub filenames: *const ManjaString,
    /// Number of exact file names.
    pub filename_count: usize,
    /// Line comment prefix.
    pub line_comment: ManjaString,
    /// Block comment opening delimiter.
    pub block_comment_start: ManjaString,
    /// Block comment closing delimiter.
    pub block_comment_end: ManjaString,
    /// Bracket pairs.
    pub brackets: *const ManjaBracketPairV1,
    /// Number of bracket pairs.
    pub bracket_count: usize,
    /// Highlight query source.
    pub highlights_query: ManjaString,
    /// Injection query source.
    pub injections_query: ManjaString,
    /// Locals query source.
    pub locals_query: ManjaString,
    /// Tags/outline query source.
    pub tags_query: ManjaString,
    /// Tree-sitter language ABI version supplied by the grammar.
    pub grammar_abi_version: u32,
    /// Returns a borrowed `TSLanguage` pointer.
    pub get_grammar: Option<unsafe extern "C" fn() -> *const c_void>,
}

impl ManjaLanguageDescriptorV1 {
    /// Empty descriptor with the current struct size and ABI version.
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            struct_size: std::mem::size_of::<Self>() as u32,
            abi_major: PluginAbi::MAJOR,
            abi_minor: PluginAbi::MINOR,
            id: EMPTY_STRING,
            display_name: EMPTY_STRING,
            extensions: std::ptr::null(),
            extension_count: 0,
            filenames: std::ptr::null(),
            filename_count: 0,
            line_comment: EMPTY_STRING,
            block_comment_start: EMPTY_STRING,
            block_comment_end: EMPTY_STRING,
            brackets: std::ptr::null(),
            bracket_count: 0,
            highlights_query: EMPTY_STRING,
            injections_query: EMPTY_STRING,
            locals_query: EMPTY_STRING,
            tags_query: EMPTY_STRING,
            grammar_abi_version: PluginAbi::GRAMMAR_ABI_VERSION,
            get_grammar: None,
        }
    }
}

/// Opaque syntax session handle owned by the syntax service plugin.
pub type ManjaSyntaxSession = u64;

/// One edit between document versions, using old/new byte coordinates.
#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ManjaEditDeltaV1 {
    /// Version after the edit.
    pub version: u64,
    /// Start byte in the old document.
    pub start_byte: u64,
    /// End byte in the old document.
    pub old_end_byte: u64,
    /// End byte in the new document.
    pub new_end_byte: u64,
}

/// One semantic highlight span in a document version.
#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ManjaHighlightSpanV1 {
    /// Inclusive start byte.
    pub start_byte: u64,
    /// Exclusive end byte.
    pub end_byte: u64,
    /// Index into the sink's `names` array.
    pub highlight_id: u32,
    /// Reserved flags; must be zero in ABI v1.
    pub flags: u32,
}

/// Receives one coarse highlight batch for a visible range.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ManjaHighlightSinkV1 {
    /// Size of this struct in bytes.
    pub struct_size: u32,
    /// Caller context for `emit`.
    pub user_data: *mut c_void,
    /// Copies and processes the spans during the call.
    pub emit: Option<
        unsafe extern "C" fn(
            *mut c_void,
            *const ManjaHighlightSpanV1,
            usize,
            *const ManjaString,
            usize,
        ) -> i32,
    >,
}

/// Syntax service vtable registered by a syntax plugin.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ManjaSyntaxServiceV1 {
    /// Size of this struct in bytes.
    pub struct_size: u32,
    /// ABI major version.
    pub abi_major: u32,
    /// ABI minor version.
    pub abi_minor: u32,
    /// Plugin-owned instance passed to every function.
    pub instance: *mut c_void,
    /// Starts a syntax session for a language and document version.
    pub create_session: Option<
        unsafe extern "C" fn(
            *mut c_void,
            *const ManjaHostApiV1,
            ManjaString,
            u64,
            u64,
            *mut ManjaSyntaxSession,
        ) -> i32,
    >,
    /// Applies an incremental edit and reparses the document version.
    pub apply_edit: Option<
        unsafe extern "C" fn(
            *mut c_void,
            ManjaSyntaxSession,
            u64,
            *const ManjaEditDeltaV1,
        ) -> i32,
    >,
    /// Queries highlights for a visible byte range.
    pub highlight: Option<
        unsafe extern "C" fn(
            *mut c_void,
            ManjaSyntaxSession,
            u64,
            u64,
            ManjaByteRange,
            *const ManjaHighlightSinkV1,
        ) -> i32,
    >,
    /// Releases a plugin-owned syntax session.
    pub destroy_session: Option<unsafe extern "C" fn(*mut c_void, ManjaSyntaxSession)>,
}

/// Host services passed to every plugin during activation.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ManjaHostApiV1 {
    /// Size of this struct in bytes.
    pub struct_size: u32,
    /// ABI major version.
    pub abi_major: u32,
    /// ABI minor version.
    pub abi_minor: u32,
    /// Host-owned runtime context.
    pub host: *mut c_void,
    /// Writes one diagnostic/log line.
    pub log: Option<unsafe extern "C" fn(*mut c_void, i32, ManjaString)>,
    /// Registers a language descriptor. Host copies all borrowed data.
    pub register_language:
        Option<unsafe extern "C" fn(*mut c_void, *const ManjaLanguageDescriptorV1) -> i32>,
    /// Registers the syntax service. Host copies the vtable.
    pub register_syntax_service:
        Option<unsafe extern "C" fn(*mut c_void, *const ManjaSyntaxServiceV1) -> i32>,
    /// Returns the host-owned descriptor for a language ID.
    pub find_language: Option<
        unsafe extern "C" fn(
            *mut c_void,
            ManjaString,
            *mut *const ManjaLanguageDescriptorV1,
        ) -> i32,
    >,
    /// Returns the byte length of a document version.
    pub document_length:
        Option<unsafe extern "C" fn(*mut c_void, u64, u64, *mut u64) -> i32>,
    /// Copies bytes from a document version into the caller's buffer.
    pub document_read: Option<
        unsafe extern "C" fn(*mut c_void, u64, u64, u64, *mut u8, usize, *mut usize) -> i32,
    >,
}

/// Descriptor exported by every plugin.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ManjaPluginDescriptorV1 {
    /// Size of this struct in bytes.
    pub struct_size: u32,
    /// ABI major version.
    pub abi_major: u32,
    /// ABI minor version.
    pub abi_minor: u32,
    /// Stable plugin identifier.
    pub plugin_id: ManjaString,
    /// Plugin version string.
    pub version: ManjaString,
    /// Registers contributions with the host.
    pub activate: Option<unsafe extern "C" fn(*const ManjaHostApiV1) -> i32>,
    /// Releases plugin-owned contributions.
    pub deactivate: Option<unsafe extern "C" fn() -> i32>,
}

impl ManjaPluginDescriptorV1 {
    /// Empty descriptor with the current struct size and ABI version.
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            struct_size: std::mem::size_of::<Self>() as u32,
            abi_major: PluginAbi::MAJOR,
            abi_minor: PluginAbi::MINOR,
            plugin_id: EMPTY_STRING,
            version: EMPTY_STRING,
            activate: None,
            deactivate: None,
        }
    }
}

/// Exported dynamic-plugin entry point type.
pub type ManjaPluginDescriptorFn = unsafe extern "C" fn() -> *const ManjaPluginDescriptorV1;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_matches_abi_constants() {
        assert!(PluginAbi::HEADER.contains("MANJA_PLUGIN_ABI_MAJOR 1u"));
        assert!(PluginAbi::HEADER.contains("MANJA_PLUGIN_ABI_MINOR 0u"));
        assert!(PluginAbi::HEADER.contains("MANJA_PLUGIN_ENTRY_SYMBOL"));
        assert!(PluginAbi::HEADER.contains("MANJA_GRAMMAR_ABI_VERSION 15u"));
    }

    #[test]
    fn empty_descriptors_carry_current_sizes() {
        let language = ManjaLanguageDescriptorV1::empty();
        assert_eq!(
            language.struct_size as usize,
            std::mem::size_of::<ManjaLanguageDescriptorV1>()
        );
        assert_eq!(language.abi_major, PluginAbi::MAJOR);
        assert!(language.get_grammar.is_none());

        let plugin = ManjaPluginDescriptorV1::empty();
        assert_eq!(
            plugin.struct_size as usize,
            std::mem::size_of::<ManjaPluginDescriptorV1>()
        );
        assert!(plugin.activate.is_none());
    }

    #[test]
    fn string_conversion_is_borrowed_and_validates_utf8() {
        let text = "rust";
        let string = ManjaString::from_text(text);
        assert_eq!(string.as_bytes(), b"rust");
        assert_eq!(string.to_str(), Some(text));
        assert!(ManjaString::empty().as_bytes().is_empty());
        assert_eq!(ManjaByteRange::new(2, 7).end, 7);
    }
}

use super::*;

#[repr(C)]
pub(super) struct ManjaBracketPairV1 {
    pub(super) open:  ManjaString,
    pub(super) close:  ManjaString,
}

#[repr(C)]
pub(super) struct ManjaHostApiV1 {
    pub(super) struct_size:  u32,
    pub(super) abi_major:  u32,
    pub(super) abi_minor:  u32,
    pub(super) host:  *mut c_void,
    pub(super) log:  Option<LogFn>,
    pub(super) register_syntax_service:  Option<RegisterServiceFn>,
    pub(super) document_length:  Option<DocumentLengthFn>,
    pub(super) document_read:  Option<DocumentReadFn>,
    pub(super) register_document_service:  Option<RegisterServiceFn>,
    pub(super) register_language_service:  Option<RegisterLanguageServiceFn>,
}

#[repr(C)]
pub(super) struct ManjaLanguageDescriptorV1 {
    pub(super) struct_size:  u32,
    pub(super) abi_major:  u32,
    pub(super) abi_minor:  u32,
    pub(super) id:  ManjaString,
    pub(super) display_name:  ManjaString,
    pub(super) extensions:  *const ManjaString,
    pub(super) extension_count:  usize,
    pub(super) filenames:  *const ManjaString,
    pub(super) filename_count:  usize,
    pub(super) line_comment:  ManjaString,
    pub(super) block_comment_start:  ManjaString,
    pub(super) block_comment_end:  ManjaString,
    pub(super) brackets:  *const ManjaBracketPairV1,
    pub(super) bracket_count:  usize,
    pub(super) highlights_query:  ManjaString,
    pub(super) injections_query:  ManjaString,
    pub(super) locals_query:  ManjaString,
    pub(super) tags_query:  ManjaString,
    pub(super) grammar_abi_version:  u32,
    pub(super) get_grammar:  Option<unsafe extern "C" fn() -> *const c_void>,
}

// SAFETY: the fixture descriptor points only at immutable static data.
unsafe impl Sync for ManjaLanguageDescriptorV1 {}

#[repr(C)]
pub(super) struct ManjaLanguageServiceV1 {
    pub(super) struct_size:  u32,
    pub(super) abi_major:  u32,
    pub(super) abi_minor:  u32,
    pub(super) instance:  *mut c_void,
    pub(super) descriptor:  Option<LanguageDescriptorFn>,
}

#[repr(C)]
pub(super) struct ManjaPluginDescriptorV1 {
    pub(super) struct_size:  u32,
    pub(super) abi_major:  u32,
    pub(super) abi_minor:  u32,
    pub(super) plugin_id:  ManjaString,
    pub(super) version:  ManjaString,
    pub(super) activate:  Option<unsafe extern "C" fn(*const ManjaHostApiV1) -> i32>,
    pub(super) deactivate:  Option<unsafe extern "C" fn() -> i32>,
}

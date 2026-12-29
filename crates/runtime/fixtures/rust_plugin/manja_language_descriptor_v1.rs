use super::*;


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

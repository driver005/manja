use super::*;


#[repr(C)]
pub(super) struct ManjaHostApiV1 {
    pub(super) struct_size:  u32,
    pub(super) abi_major:  u32,
    pub(super) abi_minor:  u32,
    pub(super) host:  *mut c_void,
    pub(super) log:  Option<LogFn>,
    pub(super) register_language:  Option<RegisterLanguageFn>,
    pub(super) register_syntax_service:  Option<RegisterServiceFn>,
    pub(super) find_language:  Option<FindLanguageFn>,
    pub(super) document_length:  Option<DocumentLengthFn>,
    pub(super) document_read:  Option<DocumentReadFn>,
}

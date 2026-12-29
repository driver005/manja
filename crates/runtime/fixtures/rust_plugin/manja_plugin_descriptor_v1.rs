use super::*;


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

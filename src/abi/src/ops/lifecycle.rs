use std::ffi::c_void;

use crate::{HostOpsV1, PluginDescriptor, Status, Value};

pub type DescribeFn = Option<
    unsafe extern "C" fn(
        host: *const HostOpsV1,
        out_descriptor: *mut PluginDescriptor,
        status: *mut Status,
    ),
>;

pub type CreateFn = Option<
    unsafe extern "C" fn(
        host: *const HostOpsV1,
        config: *const Value,
        out_plugin: *mut *mut c_void,
        status: *mut Status,
    ),
>;

pub type DestroyFn = Option<unsafe extern "C" fn(plugin: *mut c_void)>;

pub trait Plugin: Send + Sized + 'static {
    fn describe() -> PluginDescriptor;

    fn create(host: &HostOpsV1, config: &Value) -> Result<Self, Status>;

    fn destroy(self: Box<Self>);
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PluginOpsV1 {
    pub struct_size: u32,
    pub abi_major: u32,
    pub abi_minor: u32,
    pub describe: DescribeFn,
    pub create: CreateFn,
    pub destroy: DestroyFn,
}

pub struct PluginRunner {
    ops: *const PluginOpsV1,
    plugin: *mut c_void,
}

impl PluginRunner {
    pub unsafe fn new(ops: *const PluginOpsV1, plugin: *mut c_void) -> Result<Self, Status> {
        let Some(ops_ref) = (unsafe { ops.as_ref() }) else {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        };
        super::runner::validate(
            ops_ref.struct_size,
            ops_ref.abi_major,
            std::mem::size_of::<PluginOpsV1>() as u32,
        )?;
        if plugin.is_null() {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        }
        Ok(Self { ops, plugin })
    }

    pub unsafe fn create(
        ops: *const PluginOpsV1,
        host: &HostOpsV1,
        config: &Value,
    ) -> Result<Self, Status> {
        let Some(ops_ref) = (unsafe { ops.as_ref() }) else {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        };
        super::runner::validate(
            ops_ref.struct_size,
            ops_ref.abi_major,
            std::mem::size_of::<PluginOpsV1>() as u32,
        )?;
        let plugin = unsafe { super::runner::create(ops_ref.create, host, config) }?;
        Ok(Self { ops, plugin })
    }

    pub fn describe(&self, host: &HostOpsV1) -> Result<PluginDescriptor, Status> {
        unsafe { super::runner::describe((*self.ops).describe, host) }
    }

    pub fn destroy(self) {
        unsafe { super::runner::destroy((*self.ops).destroy, self.plugin) }
    }
}

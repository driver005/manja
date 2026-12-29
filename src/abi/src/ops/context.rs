use std::ffi::c_void;

use crate::{CallInfoV1, ContextRequest, ContextResponse, CreateFn, DescribeFn, DestroyFn, Status};

pub type ContextResolveFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const ContextRequest,
        out_response: *mut ContextResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub trait ContextDriver {
    fn resolve(
        &self,
        request: &ContextRequest,
        call: &CallInfoV1,
    ) -> Result<ContextResponse, Status>;
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ContextOpsV1 {
    pub struct_size: u32,
    pub abi_major: u32,
    pub abi_minor: u32,
    pub describe: DescribeFn,
    pub create: CreateFn,
    pub destroy: DestroyFn,
    pub resolve: ContextResolveFn,
}

pub struct ContextRunner {
    ops: *const ContextOpsV1,
    plugin: *mut c_void,
}

impl ContextRunner {
    pub unsafe fn new(ops: *const ContextOpsV1, plugin: *mut c_void) -> Result<Self, Status> {
        let Some(ops_ref) = (unsafe { ops.as_ref() }) else {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        };
        super::runner::validate(
            ops_ref.struct_size,
            ops_ref.abi_major,
            std::mem::size_of::<ContextOpsV1>() as u32,
        )?;
        if plugin.is_null() {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        }
        Ok(Self { ops, plugin })
    }

    pub unsafe fn create(
        ops: *const ContextOpsV1,
        host: &crate::HostOpsV1,
        config: &crate::Value,
    ) -> Result<Self, Status> {
        let Some(ops_ref) = (unsafe { ops.as_ref() }) else {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        };
        super::runner::validate(
            ops_ref.struct_size,
            ops_ref.abi_major,
            std::mem::size_of::<ContextOpsV1>() as u32,
        )?;
        let plugin = unsafe { super::runner::create(ops_ref.create, host, config) }?;
        Ok(Self { ops, plugin })
    }

    pub fn describe(&self, host: &crate::HostOpsV1) -> Result<crate::PluginDescriptor, Status> {
        unsafe { super::runner::describe((*self.ops).describe, host) }
    }

    pub fn resolve(
        &self,
        request: &crate::ContextRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::ContextResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).resolve, self.plugin, request, call) }
    }

    pub fn destroy(self) {
        unsafe { super::runner::destroy((*self.ops).destroy, self.plugin) }
    }
}

pub struct ContextBridge {
    ops: *const ContextOpsV1,
    driver: *mut dyn ContextDriver,
}

impl ContextBridge {
    pub unsafe fn new(
        ops: *const ContextOpsV1,
        driver: *mut dyn ContextDriver,
    ) -> Result<Self, Status> {
        let Some(ops_ref) = (unsafe { ops.as_ref() }) else {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        };
        super::runner::validate(
            ops_ref.struct_size,
            ops_ref.abi_major,
            std::mem::size_of::<ContextOpsV1>() as u32,
        )?;
        if (driver as *mut c_void).is_null() {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        }
        Ok(Self { ops, driver })
    }

    pub fn ops(&self) -> *const ContextOpsV1 {
        self.ops
    }

    pub fn driver(&self) -> *mut dyn ContextDriver {
        self.driver
    }
}

impl ContextDriver for ContextBridge {
    fn resolve(
        &self,
        request: &crate::ContextRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::ContextResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).resolve,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }
}

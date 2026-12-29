use std::ffi::c_void;

use crate::{
    CallInfoV1, CreateFn, DescribeFn, DestroyFn, ExecuteToolRequest, ListToolsResponse, Status,
    ToolExecutionResult,
};

pub type ToolListFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        out_response: *mut ListToolsResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type ToolExecuteFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const ExecuteToolRequest,
        out_response: *mut ToolExecutionResult,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub trait ToolDriver {
    fn list(&self, call: &CallInfoV1) -> Result<ListToolsResponse, Status>;

    fn execute(
        &mut self,
        request: &ExecuteToolRequest,
        call: &CallInfoV1,
    ) -> Result<ToolExecutionResult, Status>;
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ToolOpsV1 {
    pub struct_size: u32,
    pub abi_major: u32,
    pub abi_minor: u32,
    pub describe: DescribeFn,
    pub create: CreateFn,
    pub destroy: DestroyFn,
    pub list: ToolListFn,
    pub execute: ToolExecuteFn,
}

pub struct ToolRunner {
    ops: *const ToolOpsV1,
    plugin: *mut c_void,
}

impl ToolRunner {
    pub unsafe fn new(ops: *const ToolOpsV1, plugin: *mut c_void) -> Result<Self, Status> {
        let Some(ops_ref) = (unsafe { ops.as_ref() }) else {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        };
        super::runner::validate(
            ops_ref.struct_size,
            ops_ref.abi_major,
            std::mem::size_of::<ToolOpsV1>() as u32,
        )?;
        if plugin.is_null() {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        }
        Ok(Self { ops, plugin })
    }

    pub unsafe fn create(
        ops: *const ToolOpsV1,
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
            std::mem::size_of::<ToolOpsV1>() as u32,
        )?;
        let plugin = unsafe { super::runner::create(ops_ref.create, host, config) }?;
        Ok(Self { ops, plugin })
    }

    pub fn describe(&self, host: &crate::HostOpsV1) -> Result<crate::PluginDescriptor, Status> {
        unsafe { super::runner::describe((*self.ops).describe, host) }
    }

    pub fn list(&self, call: &crate::CallInfoV1) -> Result<crate::ListToolsResponse, Status> {
        unsafe { super::runner::call_out((*self.ops).list, self.plugin, call) }
    }

    pub fn execute(
        &self,
        request: &crate::ExecuteToolRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::ToolExecutionResult, Status> {
        unsafe { super::runner::call_in_out((*self.ops).execute, self.plugin, request, call) }
    }

    pub fn destroy(self) {
        unsafe { super::runner::destroy((*self.ops).destroy, self.plugin) }
    }
}

pub struct ToolBridge {
    ops: *const ToolOpsV1,
    driver: *mut dyn ToolDriver,
}

impl ToolBridge {
    pub unsafe fn new(ops: *const ToolOpsV1, driver: *mut dyn ToolDriver) -> Result<Self, Status> {
        let Some(ops_ref) = (unsafe { ops.as_ref() }) else {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        };
        super::runner::validate(
            ops_ref.struct_size,
            ops_ref.abi_major,
            std::mem::size_of::<ToolOpsV1>() as u32,
        )?;
        if (driver as *mut c_void).is_null() {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        }
        Ok(Self { ops, driver })
    }

    pub fn ops(&self) -> *const ToolOpsV1 {
        self.ops
    }

    pub fn driver(&self) -> *mut dyn ToolDriver {
        self.driver
    }
}

impl ToolDriver for ToolBridge {
    fn list(&self, call: &crate::CallInfoV1) -> Result<crate::ListToolsResponse, Status> {
        unsafe { super::runner::call_out((*self.ops).list, self.driver as *mut c_void, call) }
    }

    fn execute(
        &mut self,
        request: &crate::ExecuteToolRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::ToolExecutionResult, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).execute,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }
}

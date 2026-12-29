use std::ffi::c_void;

use crate::{CallInfoV1, ExecuteToolRequest, ListToolsResponse, Status, ToolExecutionResult};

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
    pub list: ToolListFn,
    pub execute: ToolExecuteFn,
}

pub struct ToolRunner<'a> {
    ops: *const ToolOpsV1,
    instance: *mut c_void,
    _marker: std::marker::PhantomData<&'a crate::PluginInstance>,
}

impl<'a> ToolRunner<'a> {
    pub unsafe fn from_raw(
        ops: *const ToolOpsV1,
        instance: *mut c_void,
    ) -> Result<ToolRunner<'static>, Status> {
        let Some(ops_ref) = (unsafe { ops.as_ref() }) else {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        };
        super::runner::validate_header(ops_ref.struct_size, ops_ref.abi_major)?;
        if instance.is_null() {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        }
        Ok(ToolRunner {
            ops,
            instance,
            _marker: std::marker::PhantomData,
        })
    }

    fn op<F: Copy>(&self, offset: usize) -> Option<F> {
        unsafe { super::runner::op_at::<F>(self.ops.cast::<u8>(), (*self.ops).struct_size, offset) }
    }

    pub fn list(&self, call: &crate::CallInfoV1) -> Result<crate::ListToolsResponse, Status> {
        let Some(Some(f)) = self.op::<ToolListFn>(std::mem::offset_of!(ToolOpsV1, list)) else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_out(Some(f), self.instance, call) }
    }

    pub fn execute(
        &self,
        request: &crate::ExecuteToolRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::ToolExecutionResult, Status> {
        let Some(Some(f)) = self.op::<ToolExecuteFn>(std::mem::offset_of!(ToolOpsV1, execute))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }
}

impl ToolDriver for ToolRunner<'_> {
    fn list(&self, call: &crate::CallInfoV1) -> Result<crate::ListToolsResponse, Status> {
        let Some(Some(f)) = self.op::<ToolListFn>(std::mem::offset_of!(ToolOpsV1, list)) else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_out(Some(f), self.instance, call) }
    }

    fn execute(
        &mut self,
        request: &crate::ExecuteToolRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::ToolExecutionResult, Status> {
        let Some(Some(f)) = self.op::<ToolExecuteFn>(std::mem::offset_of!(ToolOpsV1, execute))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }
}

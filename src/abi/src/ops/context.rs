use std::ffi::c_void;

use crate::{CallInfoV1, ContextRequest, ContextResponse, Status};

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
    pub resolve: ContextResolveFn,
}

pub struct ContextRunner<'a> {
    ops: *const ContextOpsV1,
    instance: *mut c_void,
    _marker: std::marker::PhantomData<&'a crate::PluginInstance>,
}

impl<'a> ContextRunner<'a> {
    pub unsafe fn from_raw(
        ops: *const ContextOpsV1,
        instance: *mut c_void,
    ) -> Result<ContextRunner<'static>, Status> {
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
        Ok(ContextRunner {
            ops,
            instance,
            _marker: std::marker::PhantomData,
        })
    }

    fn op<F: Copy>(&self, offset: usize) -> Option<F> {
        unsafe { super::runner::op_at::<F>(self.ops.cast::<u8>(), (*self.ops).struct_size, offset) }
    }

    pub fn resolve(
        &self,
        request: &crate::ContextRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::ContextResponse, Status> {
        let Some(Some(f)) =
            self.op::<ContextResolveFn>(std::mem::offset_of!(ContextOpsV1, resolve))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }
}

impl ContextDriver for ContextRunner<'_> {
    fn resolve(
        &self,
        request: &crate::ContextRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::ContextResponse, Status> {
        let Some(Some(f)) =
            self.op::<ContextResolveFn>(std::mem::offset_of!(ContextOpsV1, resolve))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }
}

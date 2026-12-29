use std::ffi::c_void;

use crate::{CallInfoV1, PolicyDecision, PolicyRequest, Status};

pub type PolicyEvaluateFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const PolicyRequest,
        out_response: *mut PolicyDecision,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub trait PolicyDriver {
    fn evaluate(
        &self,
        request: &PolicyRequest,
        call: &CallInfoV1,
    ) -> Result<PolicyDecision, Status>;
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PolicyOpsV1 {
    pub struct_size: u32,
    pub abi_major: u32,
    pub abi_minor: u32,
    pub evaluate: PolicyEvaluateFn,
}

pub struct PolicyRunner<'a> {
    ops: *const PolicyOpsV1,
    instance: *mut c_void,
    _marker: std::marker::PhantomData<&'a crate::PluginInstance>,
}

impl<'a> PolicyRunner<'a> {
    pub unsafe fn from_raw(
        ops: *const PolicyOpsV1,
        instance: *mut c_void,
    ) -> Result<PolicyRunner<'static>, Status> {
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
        Ok(PolicyRunner {
            ops,
            instance,
            _marker: std::marker::PhantomData,
        })
    }

    fn op<F: Copy>(&self, offset: usize) -> Option<F> {
        unsafe { super::runner::op_at::<F>(self.ops.cast::<u8>(), (*self.ops).struct_size, offset) }
    }

    pub fn evaluate(
        &self,
        request: &crate::PolicyRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::PolicyDecision, Status> {
        let Some(Some(f)) =
            self.op::<PolicyEvaluateFn>(std::mem::offset_of!(PolicyOpsV1, evaluate))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }
}

impl PolicyDriver for PolicyRunner<'_> {
    fn evaluate(
        &self,
        request: &crate::PolicyRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::PolicyDecision, Status> {
        let Some(Some(f)) =
            self.op::<PolicyEvaluateFn>(std::mem::offset_of!(PolicyOpsV1, evaluate))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }
}

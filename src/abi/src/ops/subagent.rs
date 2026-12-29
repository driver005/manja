use std::ffi::c_void;

use crate::{
    CallInfoV1, Status, SubagentCancelRequest, SubagentCancelResponse, SubagentListResponse,
    SubagentSendRequest, SubagentSendResponse, SubagentSpawnRequest, SubagentSpawnResponse,
    SubagentStatusRequest, SubagentStatusResponse, SubagentWaitRequest, SubagentWaitResponse,
};

pub type SubagentSpawnFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const SubagentSpawnRequest,
        out_response: *mut SubagentSpawnResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type SubagentSendFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const SubagentSendRequest,
        out_response: *mut SubagentSendResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type SubagentWaitFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const SubagentWaitRequest,
        out_response: *mut SubagentWaitResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type SubagentCancelFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const SubagentCancelRequest,
        out_response: *mut SubagentCancelResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type SubagentListFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        out_response: *mut SubagentListResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type SubagentStatusFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const SubagentStatusRequest,
        out_response: *mut SubagentStatusResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub trait SubagentDriver {
    fn spawn(
        &mut self,
        request: &SubagentSpawnRequest,
        call: &CallInfoV1,
    ) -> Result<SubagentSpawnResponse, Status>;

    fn send(
        &mut self,
        request: &SubagentSendRequest,
        call: &CallInfoV1,
    ) -> Result<SubagentSendResponse, Status>;

    fn wait(
        &mut self,
        request: &SubagentWaitRequest,
        call: &CallInfoV1,
    ) -> Result<SubagentWaitResponse, Status>;

    fn cancel(
        &mut self,
        request: &SubagentCancelRequest,
        call: &CallInfoV1,
    ) -> Result<SubagentCancelResponse, Status>;

    fn list(&self, call: &CallInfoV1) -> Result<SubagentListResponse, Status>;

    fn status(
        &self,
        request: &SubagentStatusRequest,
        call: &CallInfoV1,
    ) -> Result<SubagentStatusResponse, Status>;
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SubagentOpsV1 {
    pub struct_size: u32,
    pub abi_major: u32,
    pub abi_minor: u32,
    pub spawn: SubagentSpawnFn,
    pub send: SubagentSendFn,
    pub wait: SubagentWaitFn,
    pub cancel: SubagentCancelFn,
    pub list: SubagentListFn,
    pub status: SubagentStatusFn,
}

pub struct SubagentRunner<'a> {
    ops: *const SubagentOpsV1,
    instance: *mut c_void,
    _marker: std::marker::PhantomData<&'a crate::PluginInstance>,
}

impl<'a> SubagentRunner<'a> {
    pub unsafe fn from_raw(
        ops: *const SubagentOpsV1,
        instance: *mut c_void,
    ) -> Result<SubagentRunner<'static>, Status> {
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
        Ok(SubagentRunner {
            ops,
            instance,
            _marker: std::marker::PhantomData,
        })
    }

    fn op<F: Copy>(&self, offset: usize) -> Option<F> {
        unsafe { super::runner::op_at::<F>(self.ops.cast::<u8>(), (*self.ops).struct_size, offset) }
    }

    pub fn spawn(
        &self,
        request: &crate::SubagentSpawnRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SubagentSpawnResponse, Status> {
        let Some(Some(f)) = self.op::<SubagentSpawnFn>(std::mem::offset_of!(SubagentOpsV1, spawn))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn send(
        &self,
        request: &crate::SubagentSendRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SubagentSendResponse, Status> {
        let Some(Some(f)) = self.op::<SubagentSendFn>(std::mem::offset_of!(SubagentOpsV1, send))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn wait(
        &self,
        request: &crate::SubagentWaitRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SubagentWaitResponse, Status> {
        let Some(Some(f)) = self.op::<SubagentWaitFn>(std::mem::offset_of!(SubagentOpsV1, wait))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn cancel(
        &self,
        request: &crate::SubagentCancelRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SubagentCancelResponse, Status> {
        let Some(Some(f)) =
            self.op::<SubagentCancelFn>(std::mem::offset_of!(SubagentOpsV1, cancel))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn list(&self, call: &crate::CallInfoV1) -> Result<crate::SubagentListResponse, Status> {
        let Some(Some(f)) = self.op::<SubagentListFn>(std::mem::offset_of!(SubagentOpsV1, list))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_out(Some(f), self.instance, call) }
    }

    pub fn status(
        &self,
        request: &crate::SubagentStatusRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SubagentStatusResponse, Status> {
        let Some(Some(f)) =
            self.op::<SubagentStatusFn>(std::mem::offset_of!(SubagentOpsV1, status))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }
}

impl SubagentDriver for SubagentRunner<'_> {
    fn spawn(
        &mut self,
        request: &crate::SubagentSpawnRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SubagentSpawnResponse, Status> {
        let Some(Some(f)) = self.op::<SubagentSpawnFn>(std::mem::offset_of!(SubagentOpsV1, spawn))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn send(
        &mut self,
        request: &crate::SubagentSendRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SubagentSendResponse, Status> {
        let Some(Some(f)) = self.op::<SubagentSendFn>(std::mem::offset_of!(SubagentOpsV1, send))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn wait(
        &mut self,
        request: &crate::SubagentWaitRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SubagentWaitResponse, Status> {
        let Some(Some(f)) = self.op::<SubagentWaitFn>(std::mem::offset_of!(SubagentOpsV1, wait))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn cancel(
        &mut self,
        request: &crate::SubagentCancelRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SubagentCancelResponse, Status> {
        let Some(Some(f)) =
            self.op::<SubagentCancelFn>(std::mem::offset_of!(SubagentOpsV1, cancel))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn list(&self, call: &crate::CallInfoV1) -> Result<crate::SubagentListResponse, Status> {
        let Some(Some(f)) = self.op::<SubagentListFn>(std::mem::offset_of!(SubagentOpsV1, list))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_out(Some(f), self.instance, call) }
    }

    fn status(
        &self,
        request: &crate::SubagentStatusRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SubagentStatusResponse, Status> {
        let Some(Some(f)) =
            self.op::<SubagentStatusFn>(std::mem::offset_of!(SubagentOpsV1, status))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }
}

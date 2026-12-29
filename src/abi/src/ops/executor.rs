use std::ffi::c_void;

use crate::{
    CallInfoV1, ExecCancelRequest, ExecResizePtyRequest, ExecResizePtyResponse, ExecRunRequest,
    ExecRunResponse, ExecSignalRequest, ExecSignalResponse, ExecStatusRequest, ExecStatusResponse,
    ExecWriteStdinRequest, ExecWriteStdinResponse, Status,
};

pub type ExecRunFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const ExecRunRequest,
        out_response: *mut ExecRunResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type ExecCancelFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const ExecCancelRequest,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type ExecStatusFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const ExecStatusRequest,
        out_response: *mut ExecStatusResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type ExecWriteStdinFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const ExecWriteStdinRequest,
        out_response: *mut ExecWriteStdinResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type ExecSignalFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const ExecSignalRequest,
        out_response: *mut ExecSignalResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type ExecResizePtyFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const ExecResizePtyRequest,
        out_response: *mut ExecResizePtyResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub trait ExecutorDriver {
    fn run(
        &mut self,
        request: &ExecRunRequest,
        call: &CallInfoV1,
    ) -> Result<ExecRunResponse, Status>;

    fn cancel(&mut self, request: &ExecCancelRequest, call: &CallInfoV1) -> Result<(), Status>;

    fn status(
        &self,
        request: &ExecStatusRequest,
        call: &CallInfoV1,
    ) -> Result<ExecStatusResponse, Status>;

    fn write_stdin(
        &mut self,
        request: &ExecWriteStdinRequest,
        call: &CallInfoV1,
    ) -> Result<ExecWriteStdinResponse, Status>;

    fn signal(
        &mut self,
        request: &ExecSignalRequest,
        call: &CallInfoV1,
    ) -> Result<ExecSignalResponse, Status>;

    fn resize_pty(
        &mut self,
        request: &ExecResizePtyRequest,
        call: &CallInfoV1,
    ) -> Result<ExecResizePtyResponse, Status>;
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ExecutorOpsV1 {
    pub struct_size: u32,
    pub abi_major: u32,
    pub abi_minor: u32,
    pub run: ExecRunFn,
    pub cancel: ExecCancelFn,
    pub status: ExecStatusFn,
    pub write_stdin: ExecWriteStdinFn,
    pub signal: ExecSignalFn,
    pub resize_pty: ExecResizePtyFn,
}

pub struct ExecutorRunner<'a> {
    ops: *const ExecutorOpsV1,
    instance: *mut c_void,
    _marker: std::marker::PhantomData<&'a crate::PluginInstance>,
}

impl<'a> ExecutorRunner<'a> {
    pub unsafe fn from_raw(
        ops: *const ExecutorOpsV1,
        instance: *mut c_void,
    ) -> Result<ExecutorRunner<'static>, Status> {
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
        Ok(ExecutorRunner {
            ops,
            instance,
            _marker: std::marker::PhantomData,
        })
    }

    fn op<F: Copy>(&self, offset: usize) -> Option<F> {
        unsafe { super::runner::op_at::<F>(self.ops.cast::<u8>(), (*self.ops).struct_size, offset) }
    }

    pub fn run(
        &self,
        request: &crate::ExecRunRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::ExecRunResponse, Status> {
        let Some(Some(f)) = self.op::<ExecRunFn>(std::mem::offset_of!(ExecutorOpsV1, run)) else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn cancel(
        &self,
        request: &crate::ExecCancelRequest,
        call: &crate::CallInfoV1,
    ) -> Result<(), Status> {
        let Some(Some(f)) = self.op::<ExecCancelFn>(std::mem::offset_of!(ExecutorOpsV1, cancel))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_unit(Some(f), self.instance, request, call) }
    }

    pub fn status(
        &self,
        request: &crate::ExecStatusRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::ExecStatusResponse, Status> {
        let Some(Some(f)) = self.op::<ExecStatusFn>(std::mem::offset_of!(ExecutorOpsV1, status))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn write_stdin(
        &self,
        request: &crate::ExecWriteStdinRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::ExecWriteStdinResponse, Status> {
        let Some(Some(f)) =
            self.op::<ExecWriteStdinFn>(std::mem::offset_of!(ExecutorOpsV1, write_stdin))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn signal(
        &self,
        request: &crate::ExecSignalRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::ExecSignalResponse, Status> {
        let Some(Some(f)) = self.op::<ExecSignalFn>(std::mem::offset_of!(ExecutorOpsV1, signal))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn resize_pty(
        &self,
        request: &crate::ExecResizePtyRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::ExecResizePtyResponse, Status> {
        let Some(Some(f)) =
            self.op::<ExecResizePtyFn>(std::mem::offset_of!(ExecutorOpsV1, resize_pty))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }
}

impl ExecutorDriver for ExecutorRunner<'_> {
    fn run(
        &mut self,
        request: &crate::ExecRunRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::ExecRunResponse, Status> {
        let Some(Some(f)) = self.op::<ExecRunFn>(std::mem::offset_of!(ExecutorOpsV1, run)) else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn cancel(
        &mut self,
        request: &crate::ExecCancelRequest,
        call: &crate::CallInfoV1,
    ) -> Result<(), Status> {
        let Some(Some(f)) = self.op::<ExecCancelFn>(std::mem::offset_of!(ExecutorOpsV1, cancel))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_unit(Some(f), self.instance, request, call) }
    }

    fn status(
        &self,
        request: &crate::ExecStatusRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::ExecStatusResponse, Status> {
        let Some(Some(f)) = self.op::<ExecStatusFn>(std::mem::offset_of!(ExecutorOpsV1, status))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn write_stdin(
        &mut self,
        request: &crate::ExecWriteStdinRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::ExecWriteStdinResponse, Status> {
        let Some(Some(f)) =
            self.op::<ExecWriteStdinFn>(std::mem::offset_of!(ExecutorOpsV1, write_stdin))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn signal(
        &mut self,
        request: &crate::ExecSignalRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::ExecSignalResponse, Status> {
        let Some(Some(f)) = self.op::<ExecSignalFn>(std::mem::offset_of!(ExecutorOpsV1, signal))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn resize_pty(
        &mut self,
        request: &crate::ExecResizePtyRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::ExecResizePtyResponse, Status> {
        let Some(Some(f)) =
            self.op::<ExecResizePtyFn>(std::mem::offset_of!(ExecutorOpsV1, resize_pty))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }
}

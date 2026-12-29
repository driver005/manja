use std::ffi::c_void;

use crate::{
    CallInfoV1, SessionCloseRequest, SessionCloseResponse, SessionCreateRequest,
    SessionCreateResponse, SessionListResponse, SessionLoadRequest, SessionLoadResponse,
    SessionResumeRequest, SessionResumeResponse, SessionSaveRequest, SessionSaveResponse, Status,
};

pub type SessionCreateFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const SessionCreateRequest,
        out_response: *mut SessionCreateResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type SessionLoadFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const SessionLoadRequest,
        out_response: *mut SessionLoadResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type SessionSaveFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const SessionSaveRequest,
        out_response: *mut SessionSaveResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type SessionListFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        out_response: *mut SessionListResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type SessionResumeFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const SessionResumeRequest,
        out_response: *mut SessionResumeResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type SessionCloseFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const SessionCloseRequest,
        out_response: *mut SessionCloseResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub trait SessionDriver {
    fn create_session(
        &mut self,
        request: &SessionCreateRequest,
        call: &CallInfoV1,
    ) -> Result<SessionCreateResponse, Status>;

    fn load(
        &self,
        request: &SessionLoadRequest,
        call: &CallInfoV1,
    ) -> Result<SessionLoadResponse, Status>;

    fn save(
        &mut self,
        request: &SessionSaveRequest,
        call: &CallInfoV1,
    ) -> Result<SessionSaveResponse, Status>;

    fn list(&self, call: &CallInfoV1) -> Result<SessionListResponse, Status>;

    fn resume(
        &mut self,
        request: &SessionResumeRequest,
        call: &CallInfoV1,
    ) -> Result<SessionResumeResponse, Status>;

    fn close(
        &mut self,
        request: &SessionCloseRequest,
        call: &CallInfoV1,
    ) -> Result<SessionCloseResponse, Status>;
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SessionOpsV1 {
    pub struct_size: u32,
    pub abi_major: u32,
    pub abi_minor: u32,
    pub create_session: SessionCreateFn,
    pub load: SessionLoadFn,
    pub save: SessionSaveFn,
    pub list: SessionListFn,
    pub resume: SessionResumeFn,
    pub close: SessionCloseFn,
}

pub struct SessionRunner<'a> {
    ops: *const SessionOpsV1,
    instance: *mut c_void,
    _marker: std::marker::PhantomData<&'a crate::PluginInstance>,
}

impl<'a> SessionRunner<'a> {
    pub unsafe fn from_raw(
        ops: *const SessionOpsV1,
        instance: *mut c_void,
    ) -> Result<SessionRunner<'static>, Status> {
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
        Ok(SessionRunner {
            ops,
            instance,
            _marker: std::marker::PhantomData,
        })
    }

    fn op<F: Copy>(&self, offset: usize) -> Option<F> {
        unsafe { super::runner::op_at::<F>(self.ops.cast::<u8>(), (*self.ops).struct_size, offset) }
    }

    pub fn create_session(
        &self,
        request: &crate::SessionCreateRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SessionCreateResponse, Status> {
        let Some(Some(f)) =
            self.op::<SessionCreateFn>(std::mem::offset_of!(SessionOpsV1, create_session))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn load(
        &self,
        request: &crate::SessionLoadRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SessionLoadResponse, Status> {
        let Some(Some(f)) = self.op::<SessionLoadFn>(std::mem::offset_of!(SessionOpsV1, load))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn save(
        &self,
        request: &crate::SessionSaveRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SessionSaveResponse, Status> {
        let Some(Some(f)) = self.op::<SessionSaveFn>(std::mem::offset_of!(SessionOpsV1, save))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn list(&self, call: &crate::CallInfoV1) -> Result<crate::SessionListResponse, Status> {
        let Some(Some(f)) = self.op::<SessionListFn>(std::mem::offset_of!(SessionOpsV1, list))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_out(Some(f), self.instance, call) }
    }

    pub fn resume(
        &self,
        request: &crate::SessionResumeRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SessionResumeResponse, Status> {
        let Some(Some(f)) = self.op::<SessionResumeFn>(std::mem::offset_of!(SessionOpsV1, resume))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn close(
        &self,
        request: &crate::SessionCloseRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SessionCloseResponse, Status> {
        let Some(Some(f)) = self.op::<SessionCloseFn>(std::mem::offset_of!(SessionOpsV1, close))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }
}

impl SessionDriver for SessionRunner<'_> {
    fn create_session(
        &mut self,
        request: &crate::SessionCreateRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SessionCreateResponse, Status> {
        let Some(Some(f)) =
            self.op::<SessionCreateFn>(std::mem::offset_of!(SessionOpsV1, create_session))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn load(
        &self,
        request: &crate::SessionLoadRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SessionLoadResponse, Status> {
        let Some(Some(f)) = self.op::<SessionLoadFn>(std::mem::offset_of!(SessionOpsV1, load))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn save(
        &mut self,
        request: &crate::SessionSaveRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SessionSaveResponse, Status> {
        let Some(Some(f)) = self.op::<SessionSaveFn>(std::mem::offset_of!(SessionOpsV1, save))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn list(&self, call: &crate::CallInfoV1) -> Result<crate::SessionListResponse, Status> {
        let Some(Some(f)) = self.op::<SessionListFn>(std::mem::offset_of!(SessionOpsV1, list))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_out(Some(f), self.instance, call) }
    }

    fn resume(
        &mut self,
        request: &crate::SessionResumeRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SessionResumeResponse, Status> {
        let Some(Some(f)) = self.op::<SessionResumeFn>(std::mem::offset_of!(SessionOpsV1, resume))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn close(
        &mut self,
        request: &crate::SessionCloseRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SessionCloseResponse, Status> {
        let Some(Some(f)) = self.op::<SessionCloseFn>(std::mem::offset_of!(SessionOpsV1, close))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }
}

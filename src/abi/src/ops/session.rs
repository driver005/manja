use std::ffi::c_void;

use crate::{
    CallInfoV1, CreateFn, DescribeFn, DestroyFn, SessionCloseRequest, SessionCloseResponse,
    SessionCreateRequest, SessionCreateResponse, SessionListResponse, SessionLoadRequest,
    SessionLoadResponse, SessionResumeRequest, SessionResumeResponse, SessionSaveRequest,
    SessionSaveResponse, Status,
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
    pub describe: DescribeFn,
    pub create: CreateFn,
    pub destroy: DestroyFn,
    pub create_session: SessionCreateFn,
    pub load: SessionLoadFn,
    pub save: SessionSaveFn,
    pub list: SessionListFn,
    pub resume: SessionResumeFn,
    pub close: SessionCloseFn,
}

pub struct SessionRunner {
    ops: *const SessionOpsV1,
    plugin: *mut c_void,
}

impl SessionRunner {
    pub unsafe fn new(ops: *const SessionOpsV1, plugin: *mut c_void) -> Result<Self, Status> {
        let Some(ops_ref) = (unsafe { ops.as_ref() }) else {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        };
        super::runner::validate(
            ops_ref.struct_size,
            ops_ref.abi_major,
            std::mem::size_of::<SessionOpsV1>() as u32,
        )?;
        if plugin.is_null() {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        }
        Ok(Self { ops, plugin })
    }

    pub unsafe fn create(
        ops: *const SessionOpsV1,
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
            std::mem::size_of::<SessionOpsV1>() as u32,
        )?;
        let plugin = unsafe { super::runner::create(ops_ref.create, host, config) }?;
        Ok(Self { ops, plugin })
    }

    pub fn describe(&self, host: &crate::HostOpsV1) -> Result<crate::PluginDescriptor, Status> {
        unsafe { super::runner::describe((*self.ops).describe, host) }
    }

    pub fn create_session(
        &self,
        request: &crate::SessionCreateRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SessionCreateResponse, Status> {
        unsafe {
            super::runner::call_in_out((*self.ops).create_session, self.plugin, request, call)
        }
    }

    pub fn load(
        &self,
        request: &crate::SessionLoadRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SessionLoadResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).load, self.plugin, request, call) }
    }

    pub fn save(
        &self,
        request: &crate::SessionSaveRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SessionSaveResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).save, self.plugin, request, call) }
    }

    pub fn list(&self, call: &crate::CallInfoV1) -> Result<crate::SessionListResponse, Status> {
        unsafe { super::runner::call_out((*self.ops).list, self.plugin, call) }
    }

    pub fn resume(
        &self,
        request: &crate::SessionResumeRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SessionResumeResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).resume, self.plugin, request, call) }
    }

    pub fn close(
        &self,
        request: &crate::SessionCloseRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SessionCloseResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).close, self.plugin, request, call) }
    }

    pub fn destroy(self) {
        unsafe { super::runner::destroy((*self.ops).destroy, self.plugin) }
    }
}

pub struct SessionBridge {
    ops: *const SessionOpsV1,
    driver: *mut dyn SessionDriver,
}

impl SessionBridge {
    pub unsafe fn new(
        ops: *const SessionOpsV1,
        driver: *mut dyn SessionDriver,
    ) -> Result<Self, Status> {
        let Some(ops_ref) = (unsafe { ops.as_ref() }) else {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        };
        super::runner::validate(
            ops_ref.struct_size,
            ops_ref.abi_major,
            std::mem::size_of::<SessionOpsV1>() as u32,
        )?;
        if (driver as *mut c_void).is_null() {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        }
        Ok(Self { ops, driver })
    }

    pub fn ops(&self) -> *const SessionOpsV1 {
        self.ops
    }

    pub fn driver(&self) -> *mut dyn SessionDriver {
        self.driver
    }
}

impl SessionDriver for SessionBridge {
    fn create_session(
        &mut self,
        request: &crate::SessionCreateRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SessionCreateResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).create_session,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }

    fn load(
        &self,
        request: &crate::SessionLoadRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SessionLoadResponse, Status> {
        unsafe {
            super::runner::call_in_out((*self.ops).load, self.driver as *mut c_void, request, call)
        }
    }

    fn save(
        &mut self,
        request: &crate::SessionSaveRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SessionSaveResponse, Status> {
        unsafe {
            super::runner::call_in_out((*self.ops).save, self.driver as *mut c_void, request, call)
        }
    }

    fn list(&self, call: &crate::CallInfoV1) -> Result<crate::SessionListResponse, Status> {
        unsafe { super::runner::call_out((*self.ops).list, self.driver as *mut c_void, call) }
    }

    fn resume(
        &mut self,
        request: &crate::SessionResumeRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SessionResumeResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).resume,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }

    fn close(
        &mut self,
        request: &crate::SessionCloseRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SessionCloseResponse, Status> {
        unsafe {
            super::runner::call_in_out((*self.ops).close, self.driver as *mut c_void, request, call)
        }
    }
}

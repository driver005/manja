use std::ffi::c_void;

use crate::{
    CallInfoV1, CreateFn, DescribeFn, DestroyFn, ExecCancelRequest, ExecResizePtyRequest,
    ExecResizePtyResponse, ExecRunRequest, ExecRunResponse, ExecSignalRequest, ExecSignalResponse,
    ExecStatusRequest, ExecStatusResponse, ExecWriteStdinRequest, ExecWriteStdinResponse, Status,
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
    pub describe: DescribeFn,
    pub create: CreateFn,
    pub destroy: DestroyFn,
    pub run: ExecRunFn,
    pub cancel: ExecCancelFn,
    pub status: ExecStatusFn,
    pub write_stdin: ExecWriteStdinFn,
    pub signal: ExecSignalFn,
    pub resize_pty: ExecResizePtyFn,
}

pub struct ExecutorRunner {
    ops: *const ExecutorOpsV1,
    plugin: *mut c_void,
}

impl ExecutorRunner {
    pub unsafe fn new(ops: *const ExecutorOpsV1, plugin: *mut c_void) -> Result<Self, Status> {
        let Some(ops_ref) = (unsafe { ops.as_ref() }) else {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        };
        super::runner::validate(
            ops_ref.struct_size,
            ops_ref.abi_major,
            std::mem::size_of::<ExecutorOpsV1>() as u32,
        )?;
        if plugin.is_null() {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        }
        Ok(Self { ops, plugin })
    }

    pub unsafe fn create(
        ops: *const ExecutorOpsV1,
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
            std::mem::size_of::<ExecutorOpsV1>() as u32,
        )?;
        let plugin = unsafe { super::runner::create(ops_ref.create, host, config) }?;
        Ok(Self { ops, plugin })
    }

    pub fn describe(&self, host: &crate::HostOpsV1) -> Result<crate::PluginDescriptor, Status> {
        unsafe { super::runner::describe((*self.ops).describe, host) }
    }

    pub fn run(
        &self,
        request: &crate::ExecRunRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::ExecRunResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).run, self.plugin, request, call) }
    }

    pub fn cancel(
        &self,
        request: &crate::ExecCancelRequest,
        call: &crate::CallInfoV1,
    ) -> Result<(), Status> {
        unsafe { super::runner::call_in_unit((*self.ops).cancel, self.plugin, request, call) }
    }

    pub fn status(
        &self,
        request: &crate::ExecStatusRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::ExecStatusResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).status, self.plugin, request, call) }
    }

    pub fn write_stdin(
        &self,
        request: &crate::ExecWriteStdinRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::ExecWriteStdinResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).write_stdin, self.plugin, request, call) }
    }

    pub fn signal(
        &self,
        request: &crate::ExecSignalRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::ExecSignalResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).signal, self.plugin, request, call) }
    }

    pub fn resize_pty(
        &self,
        request: &crate::ExecResizePtyRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::ExecResizePtyResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).resize_pty, self.plugin, request, call) }
    }

    pub fn destroy(self) {
        unsafe { super::runner::destroy((*self.ops).destroy, self.plugin) }
    }
}

pub struct ExecutorBridge {
    ops: *const ExecutorOpsV1,
    driver: *mut dyn ExecutorDriver,
}

impl ExecutorBridge {
    pub unsafe fn new(
        ops: *const ExecutorOpsV1,
        driver: *mut dyn ExecutorDriver,
    ) -> Result<Self, Status> {
        let Some(ops_ref) = (unsafe { ops.as_ref() }) else {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        };
        super::runner::validate(
            ops_ref.struct_size,
            ops_ref.abi_major,
            std::mem::size_of::<ExecutorOpsV1>() as u32,
        )?;
        if (driver as *mut c_void).is_null() {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        }
        Ok(Self { ops, driver })
    }

    pub fn ops(&self) -> *const ExecutorOpsV1 {
        self.ops
    }

    pub fn driver(&self) -> *mut dyn ExecutorDriver {
        self.driver
    }
}

impl ExecutorDriver for ExecutorBridge {
    fn run(
        &mut self,
        request: &crate::ExecRunRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::ExecRunResponse, Status> {
        unsafe {
            super::runner::call_in_out((*self.ops).run, self.driver as *mut c_void, request, call)
        }
    }

    fn cancel(
        &mut self,
        request: &crate::ExecCancelRequest,
        call: &crate::CallInfoV1,
    ) -> Result<(), Status> {
        unsafe {
            super::runner::call_in_unit(
                (*self.ops).cancel,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }

    fn status(
        &self,
        request: &crate::ExecStatusRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::ExecStatusResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).status,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }

    fn write_stdin(
        &mut self,
        request: &crate::ExecWriteStdinRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::ExecWriteStdinResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).write_stdin,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }

    fn signal(
        &mut self,
        request: &crate::ExecSignalRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::ExecSignalResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).signal,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }

    fn resize_pty(
        &mut self,
        request: &crate::ExecResizePtyRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::ExecResizePtyResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).resize_pty,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }
}

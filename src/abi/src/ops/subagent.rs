use std::ffi::c_void;

use crate::{
    CallInfoV1, CreateFn, DescribeFn, DestroyFn, Status, SubagentCancelRequest,
    SubagentCancelResponse, SubagentListResponse, SubagentSendRequest, SubagentSendResponse,
    SubagentSpawnRequest, SubagentSpawnResponse, SubagentStatusRequest, SubagentStatusResponse,
    SubagentWaitRequest, SubagentWaitResponse,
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
    pub describe: DescribeFn,
    pub create: CreateFn,
    pub destroy: DestroyFn,
    pub spawn: SubagentSpawnFn,
    pub send: SubagentSendFn,
    pub wait: SubagentWaitFn,
    pub cancel: SubagentCancelFn,
    pub list: SubagentListFn,
    pub status: SubagentStatusFn,
}

pub struct SubagentRunner {
    ops: *const SubagentOpsV1,
    plugin: *mut c_void,
}

impl SubagentRunner {
    pub unsafe fn new(ops: *const SubagentOpsV1, plugin: *mut c_void) -> Result<Self, Status> {
        let Some(ops_ref) = (unsafe { ops.as_ref() }) else {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        };
        super::runner::validate(
            ops_ref.struct_size,
            ops_ref.abi_major,
            std::mem::size_of::<SubagentOpsV1>() as u32,
        )?;
        if plugin.is_null() {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        }
        Ok(Self { ops, plugin })
    }

    pub unsafe fn create(
        ops: *const SubagentOpsV1,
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
            std::mem::size_of::<SubagentOpsV1>() as u32,
        )?;
        let plugin = unsafe { super::runner::create(ops_ref.create, host, config) }?;
        Ok(Self { ops, plugin })
    }

    pub fn describe(&self, host: &crate::HostOpsV1) -> Result<crate::PluginDescriptor, Status> {
        unsafe { super::runner::describe((*self.ops).describe, host) }
    }

    pub fn spawn(
        &self,
        request: &crate::SubagentSpawnRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SubagentSpawnResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).spawn, self.plugin, request, call) }
    }

    pub fn send(
        &self,
        request: &crate::SubagentSendRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SubagentSendResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).send, self.plugin, request, call) }
    }

    pub fn wait(
        &self,
        request: &crate::SubagentWaitRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SubagentWaitResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).wait, self.plugin, request, call) }
    }

    pub fn cancel(
        &self,
        request: &crate::SubagentCancelRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SubagentCancelResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).cancel, self.plugin, request, call) }
    }

    pub fn list(&self, call: &crate::CallInfoV1) -> Result<crate::SubagentListResponse, Status> {
        unsafe { super::runner::call_out((*self.ops).list, self.plugin, call) }
    }

    pub fn status(
        &self,
        request: &crate::SubagentStatusRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SubagentStatusResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).status, self.plugin, request, call) }
    }

    pub fn destroy(self) {
        unsafe { super::runner::destroy((*self.ops).destroy, self.plugin) }
    }
}

pub struct SubagentBridge {
    ops: *const SubagentOpsV1,
    driver: *mut dyn SubagentDriver,
}

impl SubagentBridge {
    pub unsafe fn new(
        ops: *const SubagentOpsV1,
        driver: *mut dyn SubagentDriver,
    ) -> Result<Self, Status> {
        let Some(ops_ref) = (unsafe { ops.as_ref() }) else {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        };
        super::runner::validate(
            ops_ref.struct_size,
            ops_ref.abi_major,
            std::mem::size_of::<SubagentOpsV1>() as u32,
        )?;
        if (driver as *mut c_void).is_null() {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        }
        Ok(Self { ops, driver })
    }

    pub fn ops(&self) -> *const SubagentOpsV1 {
        self.ops
    }

    pub fn driver(&self) -> *mut dyn SubagentDriver {
        self.driver
    }
}

impl SubagentDriver for SubagentBridge {
    fn spawn(
        &mut self,
        request: &crate::SubagentSpawnRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SubagentSpawnResponse, Status> {
        unsafe {
            super::runner::call_in_out((*self.ops).spawn, self.driver as *mut c_void, request, call)
        }
    }

    fn send(
        &mut self,
        request: &crate::SubagentSendRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SubagentSendResponse, Status> {
        unsafe {
            super::runner::call_in_out((*self.ops).send, self.driver as *mut c_void, request, call)
        }
    }

    fn wait(
        &mut self,
        request: &crate::SubagentWaitRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SubagentWaitResponse, Status> {
        unsafe {
            super::runner::call_in_out((*self.ops).wait, self.driver as *mut c_void, request, call)
        }
    }

    fn cancel(
        &mut self,
        request: &crate::SubagentCancelRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SubagentCancelResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).cancel,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }

    fn list(&self, call: &crate::CallInfoV1) -> Result<crate::SubagentListResponse, Status> {
        unsafe { super::runner::call_out((*self.ops).list, self.driver as *mut c_void, call) }
    }

    fn status(
        &self,
        request: &crate::SubagentStatusRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SubagentStatusResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).status,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }
}

use std::ffi::c_void;

use crate::{CallInfoV1, CreateFn, DescribeFn, DestroyFn, PolicyDecision, PolicyRequest, Status};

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
    pub describe: DescribeFn,
    pub create: CreateFn,
    pub destroy: DestroyFn,
    pub evaluate: PolicyEvaluateFn,
}

pub struct PolicyRunner {
    ops: *const PolicyOpsV1,
    plugin: *mut c_void,
}

impl PolicyRunner {
    pub unsafe fn new(ops: *const PolicyOpsV1, plugin: *mut c_void) -> Result<Self, Status> {
        let Some(ops_ref) = (unsafe { ops.as_ref() }) else {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        };
        super::runner::validate(
            ops_ref.struct_size,
            ops_ref.abi_major,
            std::mem::size_of::<PolicyOpsV1>() as u32,
        )?;
        if plugin.is_null() {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        }
        Ok(Self { ops, plugin })
    }

    pub unsafe fn create(
        ops: *const PolicyOpsV1,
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
            std::mem::size_of::<PolicyOpsV1>() as u32,
        )?;
        let plugin = unsafe { super::runner::create(ops_ref.create, host, config) }?;
        Ok(Self { ops, plugin })
    }

    pub fn describe(&self, host: &crate::HostOpsV1) -> Result<crate::PluginDescriptor, Status> {
        unsafe { super::runner::describe((*self.ops).describe, host) }
    }

    pub fn evaluate(
        &self,
        request: &crate::PolicyRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::PolicyDecision, Status> {
        unsafe { super::runner::call_in_out((*self.ops).evaluate, self.plugin, request, call) }
    }

    pub fn destroy(self) {
        unsafe { super::runner::destroy((*self.ops).destroy, self.plugin) }
    }
}

pub struct PolicyBridge {
    ops: *const PolicyOpsV1,
    driver: *mut dyn PolicyDriver,
}

impl PolicyBridge {
    pub unsafe fn new(
        ops: *const PolicyOpsV1,
        driver: *mut dyn PolicyDriver,
    ) -> Result<Self, Status> {
        let Some(ops_ref) = (unsafe { ops.as_ref() }) else {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        };
        super::runner::validate(
            ops_ref.struct_size,
            ops_ref.abi_major,
            std::mem::size_of::<PolicyOpsV1>() as u32,
        )?;
        if (driver as *mut c_void).is_null() {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        }
        Ok(Self { ops, driver })
    }

    pub fn ops(&self) -> *const PolicyOpsV1 {
        self.ops
    }

    pub fn driver(&self) -> *mut dyn PolicyDriver {
        self.driver
    }
}

impl PolicyDriver for PolicyBridge {
    fn evaluate(
        &self,
        request: &crate::PolicyRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::PolicyDecision, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).evaluate,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }
}

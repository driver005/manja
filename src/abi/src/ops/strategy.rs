use std::ffi::c_void;

use crate::{
    CallInfoV1, CreateFn, DescribeFn, DestroyFn, Status, StrategyCompactRequest,
    StrategyCompactResponse, StrategyRequest, StrategyResetRequest, StrategyResetResponse,
    StrategyResponse, StrategyRestoreRequest, StrategyRestoreResponse, StrategySnapshotRequest,
    StrategySnapshotResponse,
};

pub type StrategyDecideFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const StrategyRequest,
        out_response: *mut StrategyResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type StrategySnapshotFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const StrategySnapshotRequest,
        out_response: *mut StrategySnapshotResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type StrategyRestoreFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const StrategyRestoreRequest,
        out_response: *mut StrategyRestoreResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type StrategyResetFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const StrategyResetRequest,
        out_response: *mut StrategyResetResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type StrategyCompactFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const StrategyCompactRequest,
        out_response: *mut StrategyCompactResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub trait StrategyDriver {
    fn decide(
        &mut self,
        request: &StrategyRequest,
        call: &CallInfoV1,
    ) -> Result<StrategyResponse, Status>;

    fn snapshot(
        &self,
        request: &StrategySnapshotRequest,
        call: &CallInfoV1,
    ) -> Result<StrategySnapshotResponse, Status>;

    fn restore(
        &mut self,
        request: &StrategyRestoreRequest,
        call: &CallInfoV1,
    ) -> Result<StrategyRestoreResponse, Status>;

    fn reset(
        &mut self,
        request: &StrategyResetRequest,
        call: &CallInfoV1,
    ) -> Result<StrategyResetResponse, Status>;

    fn compact(
        &mut self,
        request: &StrategyCompactRequest,
        call: &CallInfoV1,
    ) -> Result<StrategyCompactResponse, Status>;
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct StrategyOpsV1 {
    pub struct_size: u32,
    pub abi_major: u32,
    pub abi_minor: u32,
    pub describe: DescribeFn,
    pub create: CreateFn,
    pub destroy: DestroyFn,
    pub decide: StrategyDecideFn,
    pub snapshot: StrategySnapshotFn,
    pub restore: StrategyRestoreFn,
    pub reset: StrategyResetFn,
    pub compact: StrategyCompactFn,
}

pub struct StrategyRunner {
    ops: *const StrategyOpsV1,
    plugin: *mut c_void,
}

impl StrategyRunner {
    pub unsafe fn new(ops: *const StrategyOpsV1, plugin: *mut c_void) -> Result<Self, Status> {
        let Some(ops_ref) = (unsafe { ops.as_ref() }) else {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        };
        super::runner::validate(
            ops_ref.struct_size,
            ops_ref.abi_major,
            std::mem::size_of::<StrategyOpsV1>() as u32,
        )?;
        if plugin.is_null() {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        }
        Ok(Self { ops, plugin })
    }

    pub unsafe fn create(
        ops: *const StrategyOpsV1,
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
            std::mem::size_of::<StrategyOpsV1>() as u32,
        )?;
        let plugin = unsafe { super::runner::create(ops_ref.create, host, config) }?;
        Ok(Self { ops, plugin })
    }

    pub fn describe(&self, host: &crate::HostOpsV1) -> Result<crate::PluginDescriptor, Status> {
        unsafe { super::runner::describe((*self.ops).describe, host) }
    }

    pub fn decide(
        &self,
        request: &crate::StrategyRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::StrategyResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).decide, self.plugin, request, call) }
    }

    pub fn snapshot(
        &self,
        request: &crate::StrategySnapshotRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::StrategySnapshotResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).snapshot, self.plugin, request, call) }
    }

    pub fn restore(
        &self,
        request: &crate::StrategyRestoreRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::StrategyRestoreResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).restore, self.plugin, request, call) }
    }

    pub fn reset(
        &self,
        request: &crate::StrategyResetRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::StrategyResetResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).reset, self.plugin, request, call) }
    }

    pub fn compact(
        &self,
        request: &crate::StrategyCompactRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::StrategyCompactResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).compact, self.plugin, request, call) }
    }

    pub fn destroy(self) {
        unsafe { super::runner::destroy((*self.ops).destroy, self.plugin) }
    }
}

pub struct StrategyBridge {
    ops: *const StrategyOpsV1,
    driver: *mut dyn StrategyDriver,
}

impl StrategyBridge {
    pub unsafe fn new(
        ops: *const StrategyOpsV1,
        driver: *mut dyn StrategyDriver,
    ) -> Result<Self, Status> {
        let Some(ops_ref) = (unsafe { ops.as_ref() }) else {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        };
        super::runner::validate(
            ops_ref.struct_size,
            ops_ref.abi_major,
            std::mem::size_of::<StrategyOpsV1>() as u32,
        )?;
        if (driver as *mut c_void).is_null() {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        }
        Ok(Self { ops, driver })
    }

    pub fn ops(&self) -> *const StrategyOpsV1 {
        self.ops
    }

    pub fn driver(&self) -> *mut dyn StrategyDriver {
        self.driver
    }
}

impl StrategyDriver for StrategyBridge {
    fn decide(
        &mut self,
        request: &crate::StrategyRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::StrategyResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).decide,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }

    fn snapshot(
        &self,
        request: &crate::StrategySnapshotRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::StrategySnapshotResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).snapshot,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }

    fn restore(
        &mut self,
        request: &crate::StrategyRestoreRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::StrategyRestoreResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).restore,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }

    fn reset(
        &mut self,
        request: &crate::StrategyResetRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::StrategyResetResponse, Status> {
        unsafe {
            super::runner::call_in_out((*self.ops).reset, self.driver as *mut c_void, request, call)
        }
    }

    fn compact(
        &mut self,
        request: &crate::StrategyCompactRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::StrategyCompactResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).compact,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }
}

use std::ffi::c_void;

use crate::{
    CallInfoV1, Status, StrategyCompactRequest, StrategyCompactResponse, StrategyRequest,
    StrategyResetRequest, StrategyResetResponse, StrategyResponse, StrategyRestoreRequest,
    StrategyRestoreResponse, StrategySnapshotRequest, StrategySnapshotResponse,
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
    pub decide: StrategyDecideFn,
    pub snapshot: StrategySnapshotFn,
    pub restore: StrategyRestoreFn,
    pub reset: StrategyResetFn,
    pub compact: StrategyCompactFn,
}

pub struct StrategyRunner<'a> {
    ops: *const StrategyOpsV1,
    instance: *mut c_void,
    _marker: std::marker::PhantomData<&'a crate::PluginInstance>,
}

impl<'a> StrategyRunner<'a> {
    pub unsafe fn from_raw(
        ops: *const StrategyOpsV1,
        instance: *mut c_void,
    ) -> Result<StrategyRunner<'static>, Status> {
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
        Ok(StrategyRunner {
            ops,
            instance,
            _marker: std::marker::PhantomData,
        })
    }

    fn op<F: Copy>(&self, offset: usize) -> Option<F> {
        unsafe { super::runner::op_at::<F>(self.ops.cast::<u8>(), (*self.ops).struct_size, offset) }
    }

    pub fn decide(
        &self,
        request: &crate::StrategyRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::StrategyResponse, Status> {
        let Some(Some(f)) =
            self.op::<StrategyDecideFn>(std::mem::offset_of!(StrategyOpsV1, decide))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn snapshot(
        &self,
        request: &crate::StrategySnapshotRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::StrategySnapshotResponse, Status> {
        let Some(Some(f)) =
            self.op::<StrategySnapshotFn>(std::mem::offset_of!(StrategyOpsV1, snapshot))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn restore(
        &self,
        request: &crate::StrategyRestoreRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::StrategyRestoreResponse, Status> {
        let Some(Some(f)) =
            self.op::<StrategyRestoreFn>(std::mem::offset_of!(StrategyOpsV1, restore))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn reset(
        &self,
        request: &crate::StrategyResetRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::StrategyResetResponse, Status> {
        let Some(Some(f)) = self.op::<StrategyResetFn>(std::mem::offset_of!(StrategyOpsV1, reset))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn compact(
        &self,
        request: &crate::StrategyCompactRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::StrategyCompactResponse, Status> {
        let Some(Some(f)) =
            self.op::<StrategyCompactFn>(std::mem::offset_of!(StrategyOpsV1, compact))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }
}

impl StrategyDriver for StrategyRunner<'_> {
    fn decide(
        &mut self,
        request: &crate::StrategyRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::StrategyResponse, Status> {
        let Some(Some(f)) =
            self.op::<StrategyDecideFn>(std::mem::offset_of!(StrategyOpsV1, decide))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn snapshot(
        &self,
        request: &crate::StrategySnapshotRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::StrategySnapshotResponse, Status> {
        let Some(Some(f)) =
            self.op::<StrategySnapshotFn>(std::mem::offset_of!(StrategyOpsV1, snapshot))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn restore(
        &mut self,
        request: &crate::StrategyRestoreRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::StrategyRestoreResponse, Status> {
        let Some(Some(f)) =
            self.op::<StrategyRestoreFn>(std::mem::offset_of!(StrategyOpsV1, restore))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn reset(
        &mut self,
        request: &crate::StrategyResetRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::StrategyResetResponse, Status> {
        let Some(Some(f)) = self.op::<StrategyResetFn>(std::mem::offset_of!(StrategyOpsV1, reset))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn compact(
        &mut self,
        request: &crate::StrategyCompactRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::StrategyCompactResponse, Status> {
        let Some(Some(f)) =
            self.op::<StrategyCompactFn>(std::mem::offset_of!(StrategyOpsV1, compact))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }
}

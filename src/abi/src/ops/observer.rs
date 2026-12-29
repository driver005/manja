use std::ffi::c_void;

use crate::{CallInfoV1, CreateFn, DescribeFn, DestroyFn, RecordBatchRequest, Status};

pub type ObserverRecordBatchFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const RecordBatchRequest,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub trait ObserverDriver {
    fn record_batch(
        &mut self,
        request: &RecordBatchRequest,
        call: &CallInfoV1,
    ) -> Result<(), Status>;
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ObserverOpsV1 {
    pub struct_size: u32,
    pub abi_major: u32,
    pub abi_minor: u32,
    pub describe: DescribeFn,
    pub create: CreateFn,
    pub destroy: DestroyFn,
    pub record_batch: ObserverRecordBatchFn,
}

pub struct ObserverRunner {
    ops: *const ObserverOpsV1,
    plugin: *mut c_void,
}

impl ObserverRunner {
    pub unsafe fn new(ops: *const ObserverOpsV1, plugin: *mut c_void) -> Result<Self, Status> {
        let Some(ops_ref) = (unsafe { ops.as_ref() }) else {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        };
        super::runner::validate(
            ops_ref.struct_size,
            ops_ref.abi_major,
            std::mem::size_of::<ObserverOpsV1>() as u32,
        )?;
        if plugin.is_null() {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        }
        Ok(Self { ops, plugin })
    }

    pub unsafe fn create(
        ops: *const ObserverOpsV1,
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
            std::mem::size_of::<ObserverOpsV1>() as u32,
        )?;
        let plugin = unsafe { super::runner::create(ops_ref.create, host, config) }?;
        Ok(Self { ops, plugin })
    }

    pub fn describe(&self, host: &crate::HostOpsV1) -> Result<crate::PluginDescriptor, Status> {
        unsafe { super::runner::describe((*self.ops).describe, host) }
    }

    pub fn record_batch(
        &self,
        request: &crate::RecordBatchRequest,
        call: &crate::CallInfoV1,
    ) -> Result<(), Status> {
        unsafe { super::runner::call_in_unit((*self.ops).record_batch, self.plugin, request, call) }
    }

    pub fn destroy(self) {
        unsafe { super::runner::destroy((*self.ops).destroy, self.plugin) }
    }
}

pub struct ObserverBridge {
    ops: *const ObserverOpsV1,
    driver: *mut dyn ObserverDriver,
}

impl ObserverBridge {
    pub unsafe fn new(
        ops: *const ObserverOpsV1,
        driver: *mut dyn ObserverDriver,
    ) -> Result<Self, Status> {
        let Some(ops_ref) = (unsafe { ops.as_ref() }) else {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        };
        super::runner::validate(
            ops_ref.struct_size,
            ops_ref.abi_major,
            std::mem::size_of::<ObserverOpsV1>() as u32,
        )?;
        if (driver as *mut c_void).is_null() {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        }
        Ok(Self { ops, driver })
    }

    pub fn ops(&self) -> *const ObserverOpsV1 {
        self.ops
    }

    pub fn driver(&self) -> *mut dyn ObserverDriver {
        self.driver
    }
}

impl ObserverDriver for ObserverBridge {
    fn record_batch(
        &mut self,
        request: &crate::RecordBatchRequest,
        call: &crate::CallInfoV1,
    ) -> Result<(), Status> {
        unsafe {
            super::runner::call_in_unit(
                (*self.ops).record_batch,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }
}

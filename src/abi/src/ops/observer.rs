use std::ffi::c_void;

use crate::{CallInfoV1, RecordBatchRequest, Status};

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
    pub record_batch: ObserverRecordBatchFn,
}

pub struct ObserverRunner<'a> {
    ops: *const ObserverOpsV1,
    instance: *mut c_void,
    _marker: std::marker::PhantomData<&'a crate::PluginInstance>,
}

impl<'a> ObserverRunner<'a> {
    pub unsafe fn from_raw(
        ops: *const ObserverOpsV1,
        instance: *mut c_void,
    ) -> Result<ObserverRunner<'static>, Status> {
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
        Ok(ObserverRunner {
            ops,
            instance,
            _marker: std::marker::PhantomData,
        })
    }

    fn op<F: Copy>(&self, offset: usize) -> Option<F> {
        unsafe { super::runner::op_at::<F>(self.ops.cast::<u8>(), (*self.ops).struct_size, offset) }
    }

    pub fn record_batch(
        &self,
        request: &crate::RecordBatchRequest,
        call: &crate::CallInfoV1,
    ) -> Result<(), Status> {
        let Some(Some(f)) =
            self.op::<ObserverRecordBatchFn>(std::mem::offset_of!(ObserverOpsV1, record_batch))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_unit(Some(f), self.instance, request, call) }
    }
}

impl ObserverDriver for ObserverRunner<'_> {
    fn record_batch(
        &mut self,
        request: &crate::RecordBatchRequest,
        call: &crate::CallInfoV1,
    ) -> Result<(), Status> {
        let Some(Some(f)) =
            self.op::<ObserverRecordBatchFn>(std::mem::offset_of!(ObserverOpsV1, record_batch))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_unit(Some(f), self.instance, request, call) }
    }
}

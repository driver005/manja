use std::ffi::c_void;

use crate::{
    CallInfoV1, MemoryDeleteRequest, MemoryDeleteResponse, MemoryGetRequest, MemoryGetResponse,
    MemoryPutRequest, MemoryPutResponse, MemoryQueryRequest, MemoryQueryResponse, Status,
};

pub type MemoryPutFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const MemoryPutRequest,
        out_response: *mut MemoryPutResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type MemoryGetFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const MemoryGetRequest,
        out_response: *mut MemoryGetResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type MemoryQueryFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const MemoryQueryRequest,
        out_response: *mut MemoryQueryResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type MemoryDeleteFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const MemoryDeleteRequest,
        out_response: *mut MemoryDeleteResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub trait MemoryDriver {
    fn put(
        &mut self,
        request: &MemoryPutRequest,
        call: &CallInfoV1,
    ) -> Result<MemoryPutResponse, Status>;

    fn get(
        &self,
        request: &MemoryGetRequest,
        call: &CallInfoV1,
    ) -> Result<MemoryGetResponse, Status>;

    fn query(
        &self,
        request: &MemoryQueryRequest,
        call: &CallInfoV1,
    ) -> Result<MemoryQueryResponse, Status>;

    fn delete(
        &mut self,
        request: &MemoryDeleteRequest,
        call: &CallInfoV1,
    ) -> Result<MemoryDeleteResponse, Status>;
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MemoryOpsV1 {
    pub struct_size: u32,
    pub abi_major: u32,
    pub abi_minor: u32,
    pub put: MemoryPutFn,
    pub get: MemoryGetFn,
    pub query: MemoryQueryFn,
    pub delete: MemoryDeleteFn,
}

pub struct MemoryRunner<'a> {
    ops: *const MemoryOpsV1,
    instance: *mut c_void,
    _marker: std::marker::PhantomData<&'a crate::PluginInstance>,
}

impl<'a> MemoryRunner<'a> {
    pub unsafe fn from_raw(
        ops: *const MemoryOpsV1,
        instance: *mut c_void,
    ) -> Result<MemoryRunner<'static>, Status> {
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
        Ok(MemoryRunner {
            ops,
            instance,
            _marker: std::marker::PhantomData,
        })
    }

    fn op<F: Copy>(&self, offset: usize) -> Option<F> {
        unsafe { super::runner::op_at::<F>(self.ops.cast::<u8>(), (*self.ops).struct_size, offset) }
    }

    pub fn put(
        &self,
        request: &crate::MemoryPutRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::MemoryPutResponse, Status> {
        let Some(Some(f)) = self.op::<MemoryPutFn>(std::mem::offset_of!(MemoryOpsV1, put)) else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn get(
        &self,
        request: &crate::MemoryGetRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::MemoryGetResponse, Status> {
        let Some(Some(f)) = self.op::<MemoryGetFn>(std::mem::offset_of!(MemoryOpsV1, get)) else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn query(
        &self,
        request: &crate::MemoryQueryRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::MemoryQueryResponse, Status> {
        let Some(Some(f)) = self.op::<MemoryQueryFn>(std::mem::offset_of!(MemoryOpsV1, query))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn delete(
        &self,
        request: &crate::MemoryDeleteRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::MemoryDeleteResponse, Status> {
        let Some(Some(f)) = self.op::<MemoryDeleteFn>(std::mem::offset_of!(MemoryOpsV1, delete))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }
}

impl MemoryDriver for MemoryRunner<'_> {
    fn put(
        &mut self,
        request: &crate::MemoryPutRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::MemoryPutResponse, Status> {
        let Some(Some(f)) = self.op::<MemoryPutFn>(std::mem::offset_of!(MemoryOpsV1, put)) else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn get(
        &self,
        request: &crate::MemoryGetRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::MemoryGetResponse, Status> {
        let Some(Some(f)) = self.op::<MemoryGetFn>(std::mem::offset_of!(MemoryOpsV1, get)) else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn query(
        &self,
        request: &crate::MemoryQueryRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::MemoryQueryResponse, Status> {
        let Some(Some(f)) = self.op::<MemoryQueryFn>(std::mem::offset_of!(MemoryOpsV1, query))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn delete(
        &mut self,
        request: &crate::MemoryDeleteRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::MemoryDeleteResponse, Status> {
        let Some(Some(f)) = self.op::<MemoryDeleteFn>(std::mem::offset_of!(MemoryOpsV1, delete))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }
}

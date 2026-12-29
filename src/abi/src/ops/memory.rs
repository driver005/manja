use std::ffi::c_void;

use crate::{
    CallInfoV1, CreateFn, DescribeFn, DestroyFn, MemoryDeleteRequest, MemoryDeleteResponse,
    MemoryGetRequest, MemoryGetResponse, MemoryPutRequest, MemoryPutResponse, MemoryQueryRequest,
    MemoryQueryResponse, Status,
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
    pub describe: DescribeFn,
    pub create: CreateFn,
    pub destroy: DestroyFn,
    pub put: MemoryPutFn,
    pub get: MemoryGetFn,
    pub query: MemoryQueryFn,
    pub delete: MemoryDeleteFn,
}

pub struct MemoryRunner {
    ops: *const MemoryOpsV1,
    plugin: *mut c_void,
}

impl MemoryRunner {
    pub unsafe fn new(ops: *const MemoryOpsV1, plugin: *mut c_void) -> Result<Self, Status> {
        let Some(ops_ref) = (unsafe { ops.as_ref() }) else {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        };
        super::runner::validate(
            ops_ref.struct_size,
            ops_ref.abi_major,
            std::mem::size_of::<MemoryOpsV1>() as u32,
        )?;
        if plugin.is_null() {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        }
        Ok(Self { ops, plugin })
    }

    pub unsafe fn create(
        ops: *const MemoryOpsV1,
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
            std::mem::size_of::<MemoryOpsV1>() as u32,
        )?;
        let plugin = unsafe { super::runner::create(ops_ref.create, host, config) }?;
        Ok(Self { ops, plugin })
    }

    pub fn describe(&self, host: &crate::HostOpsV1) -> Result<crate::PluginDescriptor, Status> {
        unsafe { super::runner::describe((*self.ops).describe, host) }
    }

    pub fn put(
        &self,
        request: &crate::MemoryPutRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::MemoryPutResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).put, self.plugin, request, call) }
    }

    pub fn get(
        &self,
        request: &crate::MemoryGetRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::MemoryGetResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).get, self.plugin, request, call) }
    }

    pub fn query(
        &self,
        request: &crate::MemoryQueryRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::MemoryQueryResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).query, self.plugin, request, call) }
    }

    pub fn delete(
        &self,
        request: &crate::MemoryDeleteRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::MemoryDeleteResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).delete, self.plugin, request, call) }
    }

    pub fn destroy(self) {
        unsafe { super::runner::destroy((*self.ops).destroy, self.plugin) }
    }
}

pub struct MemoryBridge {
    ops: *const MemoryOpsV1,
    driver: *mut dyn MemoryDriver,
}

impl MemoryBridge {
    pub unsafe fn new(
        ops: *const MemoryOpsV1,
        driver: *mut dyn MemoryDriver,
    ) -> Result<Self, Status> {
        let Some(ops_ref) = (unsafe { ops.as_ref() }) else {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        };
        super::runner::validate(
            ops_ref.struct_size,
            ops_ref.abi_major,
            std::mem::size_of::<MemoryOpsV1>() as u32,
        )?;
        if (driver as *mut c_void).is_null() {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        }
        Ok(Self { ops, driver })
    }

    pub fn ops(&self) -> *const MemoryOpsV1 {
        self.ops
    }

    pub fn driver(&self) -> *mut dyn MemoryDriver {
        self.driver
    }
}

impl MemoryDriver for MemoryBridge {
    fn put(
        &mut self,
        request: &crate::MemoryPutRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::MemoryPutResponse, Status> {
        unsafe {
            super::runner::call_in_out((*self.ops).put, self.driver as *mut c_void, request, call)
        }
    }

    fn get(
        &self,
        request: &crate::MemoryGetRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::MemoryGetResponse, Status> {
        unsafe {
            super::runner::call_in_out((*self.ops).get, self.driver as *mut c_void, request, call)
        }
    }

    fn query(
        &self,
        request: &crate::MemoryQueryRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::MemoryQueryResponse, Status> {
        unsafe {
            super::runner::call_in_out((*self.ops).query, self.driver as *mut c_void, request, call)
        }
    }

    fn delete(
        &mut self,
        request: &crate::MemoryDeleteRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::MemoryDeleteResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).delete,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }
}

use std::ffi::c_void;

use crate::{CallInfoV1, CreateFn, DescribeFn, DestroyFn, EmbedRequest, EmbedResponse, Status};

pub type EmbeddingEmbedFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const EmbedRequest,
        out_response: *mut EmbedResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub trait EmbeddingDriver {
    fn embed(&mut self, request: &EmbedRequest, call: &CallInfoV1)
    -> Result<EmbedResponse, Status>;
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct EmbeddingOpsV1 {
    pub struct_size: u32,
    pub abi_major: u32,
    pub abi_minor: u32,
    pub describe: DescribeFn,
    pub create: CreateFn,
    pub destroy: DestroyFn,
    pub embed: EmbeddingEmbedFn,
}

pub struct EmbeddingRunner {
    ops: *const EmbeddingOpsV1,
    plugin: *mut c_void,
}

impl EmbeddingRunner {
    pub unsafe fn new(ops: *const EmbeddingOpsV1, plugin: *mut c_void) -> Result<Self, Status> {
        let Some(ops_ref) = (unsafe { ops.as_ref() }) else {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        };
        super::runner::validate(
            ops_ref.struct_size,
            ops_ref.abi_major,
            std::mem::size_of::<EmbeddingOpsV1>() as u32,
        )?;
        if plugin.is_null() {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        }
        Ok(Self { ops, plugin })
    }

    pub unsafe fn create(
        ops: *const EmbeddingOpsV1,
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
            std::mem::size_of::<EmbeddingOpsV1>() as u32,
        )?;
        let plugin = unsafe { super::runner::create(ops_ref.create, host, config) }?;
        Ok(Self { ops, plugin })
    }

    pub fn describe(&self, host: &crate::HostOpsV1) -> Result<crate::PluginDescriptor, Status> {
        unsafe { super::runner::describe((*self.ops).describe, host) }
    }

    pub fn embed(
        &self,
        request: &crate::EmbedRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::EmbedResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).embed, self.plugin, request, call) }
    }

    pub fn destroy(self) {
        unsafe { super::runner::destroy((*self.ops).destroy, self.plugin) }
    }
}

pub struct EmbeddingBridge {
    ops: *const EmbeddingOpsV1,
    driver: *mut dyn EmbeddingDriver,
}

impl EmbeddingBridge {
    pub unsafe fn new(
        ops: *const EmbeddingOpsV1,
        driver: *mut dyn EmbeddingDriver,
    ) -> Result<Self, Status> {
        let Some(ops_ref) = (unsafe { ops.as_ref() }) else {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        };
        super::runner::validate(
            ops_ref.struct_size,
            ops_ref.abi_major,
            std::mem::size_of::<EmbeddingOpsV1>() as u32,
        )?;
        if (driver as *mut c_void).is_null() {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        }
        Ok(Self { ops, driver })
    }

    pub fn ops(&self) -> *const EmbeddingOpsV1 {
        self.ops
    }

    pub fn driver(&self) -> *mut dyn EmbeddingDriver {
        self.driver
    }
}

impl EmbeddingDriver for EmbeddingBridge {
    fn embed(
        &mut self,
        request: &crate::EmbedRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::EmbedResponse, Status> {
        unsafe {
            super::runner::call_in_out((*self.ops).embed, self.driver as *mut c_void, request, call)
        }
    }
}

use std::ffi::c_void;

use crate::{
    CallInfoV1, CreateFn, DescribeFn, DestroyFn, ListModelsResponse, ModelRequest, ModelResponse,
    Status,
};

pub type ModelGenerateFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const ModelRequest,
        out_response: *mut ModelResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type ModelListModelsFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        out_response: *mut ListModelsResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub trait ModelDriver {
    fn generate(
        &mut self,
        request: &ModelRequest,
        call: &CallInfoV1,
    ) -> Result<ModelResponse, Status>;

    fn list_models(&self, call: &CallInfoV1) -> Result<ListModelsResponse, Status>;
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ModelOpsV1 {
    pub struct_size: u32,
    pub abi_major: u32,
    pub abi_minor: u32,
    pub describe: DescribeFn,
    pub create: CreateFn,
    pub destroy: DestroyFn,
    pub generate: ModelGenerateFn,
    pub list_models: ModelListModelsFn,
}

pub struct ModelRunner {
    ops: *const ModelOpsV1,
    plugin: *mut c_void,
}

impl ModelRunner {
    pub unsafe fn new(ops: *const ModelOpsV1, plugin: *mut c_void) -> Result<Self, Status> {
        let Some(ops_ref) = (unsafe { ops.as_ref() }) else {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        };
        super::runner::validate(
            ops_ref.struct_size,
            ops_ref.abi_major,
            std::mem::size_of::<ModelOpsV1>() as u32,
        )?;
        if plugin.is_null() {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        }
        Ok(Self { ops, plugin })
    }

    pub unsafe fn create(
        ops: *const ModelOpsV1,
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
            std::mem::size_of::<ModelOpsV1>() as u32,
        )?;
        let plugin = unsafe { super::runner::create(ops_ref.create, host, config) }?;
        Ok(Self { ops, plugin })
    }

    pub fn describe(&self, host: &crate::HostOpsV1) -> Result<crate::PluginDescriptor, Status> {
        unsafe { super::runner::describe((*self.ops).describe, host) }
    }

    pub fn generate(
        &self,
        request: &crate::ModelRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::ModelResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).generate, self.plugin, request, call) }
    }

    pub fn list_models(
        &self,
        call: &crate::CallInfoV1,
    ) -> Result<crate::ListModelsResponse, Status> {
        unsafe { super::runner::call_out((*self.ops).list_models, self.plugin, call) }
    }

    pub fn destroy(self) {
        unsafe { super::runner::destroy((*self.ops).destroy, self.plugin) }
    }
}

pub struct ModelBridge {
    ops: *const ModelOpsV1,
    driver: *mut dyn ModelDriver,
}

impl ModelBridge {
    pub unsafe fn new(
        ops: *const ModelOpsV1,
        driver: *mut dyn ModelDriver,
    ) -> Result<Self, Status> {
        let Some(ops_ref) = (unsafe { ops.as_ref() }) else {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        };
        super::runner::validate(
            ops_ref.struct_size,
            ops_ref.abi_major,
            std::mem::size_of::<ModelOpsV1>() as u32,
        )?;
        if (driver as *mut c_void).is_null() {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        }
        Ok(Self { ops, driver })
    }

    pub fn ops(&self) -> *const ModelOpsV1 {
        self.ops
    }

    pub fn driver(&self) -> *mut dyn ModelDriver {
        self.driver
    }
}

impl ModelDriver for ModelBridge {
    fn generate(
        &mut self,
        request: &crate::ModelRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::ModelResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).generate,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }

    fn list_models(&self, call: &crate::CallInfoV1) -> Result<crate::ListModelsResponse, Status> {
        unsafe {
            super::runner::call_out((*self.ops).list_models, self.driver as *mut c_void, call)
        }
    }
}

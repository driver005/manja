use std::ffi::c_void;

use crate::{CallInfoV1, ListModelsResponse, ModelRequest, ModelResponse, Status};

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
    pub generate: ModelGenerateFn,
    pub list_models: ModelListModelsFn,
}

pub struct ModelRunner<'a> {
    ops: *const ModelOpsV1,
    instance: *mut c_void,
    _marker: std::marker::PhantomData<&'a crate::PluginInstance>,
}

impl<'a> ModelRunner<'a> {
    pub unsafe fn from_raw(
        ops: *const ModelOpsV1,
        instance: *mut c_void,
    ) -> Result<ModelRunner<'static>, Status> {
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
        Ok(ModelRunner {
            ops,
            instance,
            _marker: std::marker::PhantomData,
        })
    }

    fn op<F: Copy>(&self, offset: usize) -> Option<F> {
        unsafe { super::runner::op_at::<F>(self.ops.cast::<u8>(), (*self.ops).struct_size, offset) }
    }

    pub fn generate(
        &self,
        request: &crate::ModelRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::ModelResponse, Status> {
        let Some(Some(f)) = self.op::<ModelGenerateFn>(std::mem::offset_of!(ModelOpsV1, generate))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn list_models(
        &self,
        call: &crate::CallInfoV1,
    ) -> Result<crate::ListModelsResponse, Status> {
        let Some(Some(f)) =
            self.op::<ModelListModelsFn>(std::mem::offset_of!(ModelOpsV1, list_models))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_out(Some(f), self.instance, call) }
    }
}

impl ModelDriver for ModelRunner<'_> {
    fn generate(
        &mut self,
        request: &crate::ModelRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::ModelResponse, Status> {
        let Some(Some(f)) = self.op::<ModelGenerateFn>(std::mem::offset_of!(ModelOpsV1, generate))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn list_models(&self, call: &crate::CallInfoV1) -> Result<crate::ListModelsResponse, Status> {
        let Some(Some(f)) =
            self.op::<ModelListModelsFn>(std::mem::offset_of!(ModelOpsV1, list_models))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_out(Some(f), self.instance, call) }
    }
}

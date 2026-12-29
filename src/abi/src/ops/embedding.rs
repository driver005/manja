use std::ffi::c_void;

use crate::{CallInfoV1, EmbedRequest, EmbedResponse, Status};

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
    pub embed: EmbeddingEmbedFn,
}

pub struct EmbeddingRunner<'a> {
    ops: *const EmbeddingOpsV1,
    instance: *mut c_void,
    _marker: std::marker::PhantomData<&'a crate::PluginInstance>,
}

impl<'a> EmbeddingRunner<'a> {
    pub unsafe fn from_raw(
        ops: *const EmbeddingOpsV1,
        instance: *mut c_void,
    ) -> Result<EmbeddingRunner<'static>, Status> {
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
        Ok(EmbeddingRunner {
            ops,
            instance,
            _marker: std::marker::PhantomData,
        })
    }

    fn op<F: Copy>(&self, offset: usize) -> Option<F> {
        unsafe { super::runner::op_at::<F>(self.ops.cast::<u8>(), (*self.ops).struct_size, offset) }
    }

    pub fn embed(
        &self,
        request: &crate::EmbedRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::EmbedResponse, Status> {
        let Some(Some(f)) =
            self.op::<EmbeddingEmbedFn>(std::mem::offset_of!(EmbeddingOpsV1, embed))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }
}

impl EmbeddingDriver for EmbeddingRunner<'_> {
    fn embed(
        &mut self,
        request: &crate::EmbedRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::EmbedResponse, Status> {
        let Some(Some(f)) =
            self.op::<EmbeddingEmbedFn>(std::mem::offset_of!(EmbeddingOpsV1, embed))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }
}

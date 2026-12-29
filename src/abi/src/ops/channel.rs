use std::ffi::c_void;

use crate::{CallInfoV1, SendMessageRequest, SendMessageResponse, Status};

pub type ChannelSendFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const SendMessageRequest,
        out_response: *mut SendMessageResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub trait ChannelDriver {
    fn send(
        &mut self,
        request: &SendMessageRequest,
        call: &CallInfoV1,
    ) -> Result<SendMessageResponse, Status>;
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ChannelOpsV1 {
    pub struct_size: u32,
    pub abi_major: u32,
    pub abi_minor: u32,
    pub send: ChannelSendFn,
}

pub struct ChannelRunner<'a> {
    ops: *const ChannelOpsV1,
    instance: *mut c_void,
    _marker: std::marker::PhantomData<&'a crate::PluginInstance>,
}

impl<'a> ChannelRunner<'a> {
    pub unsafe fn from_raw(
        ops: *const ChannelOpsV1,
        instance: *mut c_void,
    ) -> Result<ChannelRunner<'static>, Status> {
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
        Ok(ChannelRunner {
            ops,
            instance,
            _marker: std::marker::PhantomData,
        })
    }

    fn op<F: Copy>(&self, offset: usize) -> Option<F> {
        unsafe { super::runner::op_at::<F>(self.ops.cast::<u8>(), (*self.ops).struct_size, offset) }
    }

    pub fn send(
        &self,
        request: &crate::SendMessageRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SendMessageResponse, Status> {
        let Some(Some(f)) = self.op::<ChannelSendFn>(std::mem::offset_of!(ChannelOpsV1, send))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }
}

impl ChannelDriver for ChannelRunner<'_> {
    fn send(
        &mut self,
        request: &crate::SendMessageRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SendMessageResponse, Status> {
        let Some(Some(f)) = self.op::<ChannelSendFn>(std::mem::offset_of!(ChannelOpsV1, send))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }
}

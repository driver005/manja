use std::ffi::c_void;

use crate::{
    CallInfoV1, Status, TurnCancelRequest, TurnCancelResponse, TurnEventsRequest,
    TurnEventsResponse, TurnStartRequest, TurnStartResponse, TurnStatusRequest, TurnStatusResponse,
};

pub type TurnStartFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const TurnStartRequest,
        out_response: *mut TurnStartResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type TurnCancelFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const TurnCancelRequest,
        out_response: *mut TurnCancelResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type TurnStatusFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const TurnStatusRequest,
        out_response: *mut TurnStatusResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type TurnEventsFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const TurnEventsRequest,
        out_response: *mut TurnEventsResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub trait TurnDriver {
    fn start_turn(
        &mut self,
        request: &TurnStartRequest,
        call: &CallInfoV1,
    ) -> Result<TurnStartResponse, Status>;

    fn cancel_turn(
        &mut self,
        request: &TurnCancelRequest,
        call: &CallInfoV1,
    ) -> Result<TurnCancelResponse, Status>;

    fn get_turn_status(
        &self,
        request: &TurnStatusRequest,
        call: &CallInfoV1,
    ) -> Result<TurnStatusResponse, Status>;

    fn get_turn_events(
        &self,
        request: &TurnEventsRequest,
        call: &CallInfoV1,
    ) -> Result<TurnEventsResponse, Status>;
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct TurnOpsV1 {
    pub struct_size: u32,
    pub abi_major: u32,
    pub abi_minor: u32,
    pub start_turn: TurnStartFn,
    pub cancel_turn: TurnCancelFn,
    pub get_turn_status: TurnStatusFn,
    pub get_turn_events: TurnEventsFn,
}

pub struct TurnRunner<'a> {
    ops: *const TurnOpsV1,
    instance: *mut c_void,
    _marker: std::marker::PhantomData<&'a crate::PluginInstance>,
}

impl<'a> TurnRunner<'a> {
    pub unsafe fn from_raw(
        ops: *const TurnOpsV1,
        instance: *mut c_void,
    ) -> Result<TurnRunner<'static>, Status> {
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
        Ok(TurnRunner {
            ops,
            instance,
            _marker: std::marker::PhantomData,
        })
    }

    fn op<F: Copy>(&self, offset: usize) -> Option<F> {
        unsafe { super::runner::op_at::<F>(self.ops.cast::<u8>(), (*self.ops).struct_size, offset) }
    }

    pub fn start_turn(
        &self,
        request: &crate::TurnStartRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::TurnStartResponse, Status> {
        let Some(Some(f)) = self.op::<TurnStartFn>(std::mem::offset_of!(TurnOpsV1, start_turn))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn cancel_turn(
        &self,
        request: &crate::TurnCancelRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::TurnCancelResponse, Status> {
        let Some(Some(f)) = self.op::<TurnCancelFn>(std::mem::offset_of!(TurnOpsV1, cancel_turn))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn get_turn_status(
        &self,
        request: &crate::TurnStatusRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::TurnStatusResponse, Status> {
        let Some(Some(f)) =
            self.op::<TurnStatusFn>(std::mem::offset_of!(TurnOpsV1, get_turn_status))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn get_turn_events(
        &self,
        request: &crate::TurnEventsRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::TurnEventsResponse, Status> {
        let Some(Some(f)) =
            self.op::<TurnEventsFn>(std::mem::offset_of!(TurnOpsV1, get_turn_events))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }
}

impl TurnDriver for TurnRunner<'_> {
    fn start_turn(
        &mut self,
        request: &crate::TurnStartRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::TurnStartResponse, Status> {
        let Some(Some(f)) = self.op::<TurnStartFn>(std::mem::offset_of!(TurnOpsV1, start_turn))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn cancel_turn(
        &mut self,
        request: &crate::TurnCancelRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::TurnCancelResponse, Status> {
        let Some(Some(f)) = self.op::<TurnCancelFn>(std::mem::offset_of!(TurnOpsV1, cancel_turn))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn get_turn_status(
        &self,
        request: &crate::TurnStatusRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::TurnStatusResponse, Status> {
        let Some(Some(f)) =
            self.op::<TurnStatusFn>(std::mem::offset_of!(TurnOpsV1, get_turn_status))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn get_turn_events(
        &self,
        request: &crate::TurnEventsRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::TurnEventsResponse, Status> {
        let Some(Some(f)) =
            self.op::<TurnEventsFn>(std::mem::offset_of!(TurnOpsV1, get_turn_events))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }
}

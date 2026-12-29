use std::ffi::c_void;

use crate::{
    CallInfoV1, CreateFn, DescribeFn, DestroyFn, Status, TurnCancelRequest, TurnCancelResponse,
    TurnEventsRequest, TurnEventsResponse, TurnStartRequest, TurnStartResponse, TurnStatusRequest,
    TurnStatusResponse,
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
    pub describe: DescribeFn,
    pub create: CreateFn,
    pub destroy: DestroyFn,
    pub start_turn: TurnStartFn,
    pub cancel_turn: TurnCancelFn,
    pub get_turn_status: TurnStatusFn,
    pub get_turn_events: TurnEventsFn,
}

pub struct TurnRunner {
    ops: *const TurnOpsV1,
    plugin: *mut c_void,
}

impl TurnRunner {
    pub unsafe fn new(ops: *const TurnOpsV1, plugin: *mut c_void) -> Result<Self, Status> {
        let Some(ops_ref) = (unsafe { ops.as_ref() }) else {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        };
        super::runner::validate(
            ops_ref.struct_size,
            ops_ref.abi_major,
            std::mem::size_of::<TurnOpsV1>() as u32,
        )?;
        if plugin.is_null() {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        }
        Ok(Self { ops, plugin })
    }

    pub unsafe fn create(
        ops: *const TurnOpsV1,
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
            std::mem::size_of::<TurnOpsV1>() as u32,
        )?;
        let plugin = unsafe { super::runner::create(ops_ref.create, host, config) }?;
        Ok(Self { ops, plugin })
    }

    pub fn describe(&self, host: &crate::HostOpsV1) -> Result<crate::PluginDescriptor, Status> {
        unsafe { super::runner::describe((*self.ops).describe, host) }
    }

    pub fn start_turn(
        &self,
        request: &crate::TurnStartRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::TurnStartResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).start_turn, self.plugin, request, call) }
    }

    pub fn cancel_turn(
        &self,
        request: &crate::TurnCancelRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::TurnCancelResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).cancel_turn, self.plugin, request, call) }
    }

    pub fn get_turn_status(
        &self,
        request: &crate::TurnStatusRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::TurnStatusResponse, Status> {
        unsafe {
            super::runner::call_in_out((*self.ops).get_turn_status, self.plugin, request, call)
        }
    }

    pub fn get_turn_events(
        &self,
        request: &crate::TurnEventsRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::TurnEventsResponse, Status> {
        unsafe {
            super::runner::call_in_out((*self.ops).get_turn_events, self.plugin, request, call)
        }
    }

    pub fn destroy(self) {
        unsafe { super::runner::destroy((*self.ops).destroy, self.plugin) }
    }
}

pub struct TurnBridge {
    ops: *const TurnOpsV1,
    driver: *mut dyn TurnDriver,
}

impl TurnBridge {
    pub unsafe fn new(ops: *const TurnOpsV1, driver: *mut dyn TurnDriver) -> Result<Self, Status> {
        let Some(ops_ref) = (unsafe { ops.as_ref() }) else {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        };
        super::runner::validate(
            ops_ref.struct_size,
            ops_ref.abi_major,
            std::mem::size_of::<TurnOpsV1>() as u32,
        )?;
        if (driver as *mut c_void).is_null() {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        }
        Ok(Self { ops, driver })
    }

    pub fn ops(&self) -> *const TurnOpsV1 {
        self.ops
    }

    pub fn driver(&self) -> *mut dyn TurnDriver {
        self.driver
    }
}

impl TurnDriver for TurnBridge {
    fn start_turn(
        &mut self,
        request: &crate::TurnStartRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::TurnStartResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).start_turn,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }

    fn cancel_turn(
        &mut self,
        request: &crate::TurnCancelRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::TurnCancelResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).cancel_turn,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }

    fn get_turn_status(
        &self,
        request: &crate::TurnStatusRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::TurnStatusResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).get_turn_status,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }

    fn get_turn_events(
        &self,
        request: &crate::TurnEventsRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::TurnEventsResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).get_turn_events,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }
}

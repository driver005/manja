use std::ffi::c_void;

use crate::{
    CallInfoV1, CreateFn, DescribeFn, DestroyFn, SendMessageRequest, SendMessageResponse, Status,
};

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
    pub describe: DescribeFn,
    pub create: CreateFn,
    pub destroy: DestroyFn,
    pub send: ChannelSendFn,
}

pub struct ChannelRunner {
    ops: *const ChannelOpsV1,
    plugin: *mut c_void,
}

impl ChannelRunner {
    pub unsafe fn new(ops: *const ChannelOpsV1, plugin: *mut c_void) -> Result<Self, Status> {
        let Some(ops_ref) = (unsafe { ops.as_ref() }) else {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        };
        super::runner::validate(
            ops_ref.struct_size,
            ops_ref.abi_major,
            std::mem::size_of::<ChannelOpsV1>() as u32,
        )?;
        if plugin.is_null() {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        }
        Ok(Self { ops, plugin })
    }

    pub unsafe fn create(
        ops: *const ChannelOpsV1,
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
            std::mem::size_of::<ChannelOpsV1>() as u32,
        )?;
        let plugin = unsafe { super::runner::create(ops_ref.create, host, config) }?;
        Ok(Self { ops, plugin })
    }

    pub fn describe(&self, host: &crate::HostOpsV1) -> Result<crate::PluginDescriptor, Status> {
        unsafe { super::runner::describe((*self.ops).describe, host) }
    }

    pub fn send(
        &self,
        request: &crate::SendMessageRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SendMessageResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).send, self.plugin, request, call) }
    }

    pub fn destroy(self) {
        unsafe { super::runner::destroy((*self.ops).destroy, self.plugin) }
    }
}

pub struct ChannelBridge {
    ops: *const ChannelOpsV1,
    driver: *mut dyn ChannelDriver,
}

impl ChannelBridge {
    pub unsafe fn new(
        ops: *const ChannelOpsV1,
        driver: *mut dyn ChannelDriver,
    ) -> Result<Self, Status> {
        let Some(ops_ref) = (unsafe { ops.as_ref() }) else {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        };
        super::runner::validate(
            ops_ref.struct_size,
            ops_ref.abi_major,
            std::mem::size_of::<ChannelOpsV1>() as u32,
        )?;
        if (driver as *mut c_void).is_null() {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        }
        Ok(Self { ops, driver })
    }

    pub fn ops(&self) -> *const ChannelOpsV1 {
        self.ops
    }

    pub fn driver(&self) -> *mut dyn ChannelDriver {
        self.driver
    }
}

impl ChannelDriver for ChannelBridge {
    fn send(
        &mut self,
        request: &crate::SendMessageRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::SendMessageResponse, Status> {
        unsafe {
            super::runner::call_in_out((*self.ops).send, self.driver as *mut c_void, request, call)
        }
    }
}

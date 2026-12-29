use std::ffi::c_void;

use crate::{Bytes, CallId, OptF32, Status, Str, Value};

pub type StreamEmitFn = Option<
    unsafe extern "C" fn(
        host_context: *mut c_void,
        call_id: CallId,
        seq: u64,
        payload: *const Value,
        status: *mut Status,
    ),
>;

pub type StreamDoneFn = Option<unsafe extern "C" fn(host_context: *mut c_void, call_id: CallId)>;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct StreamSinkV1 {
    pub host_context: *mut c_void,
    pub emit: StreamEmitFn,
    pub done: StreamDoneFn,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExecStream {
    Stdout = 0,
    Stderr = 1,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ExecOutputEvent {
    pub execution_id: Str,
    pub seq: u64,
    pub stream: ExecStream,
    pub data: Bytes,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ToolProgressEvent {
    pub call_id: CallId,
    pub seq: u64,
    pub message: Str,
    pub fraction: OptF32,
}

use crate::{CallId, KeyValue, Str};

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogLevel {
    Trace = 0,
    Debug = 1,
    Info = 2,
    Warn = 3,
    Error = 4,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct LogRequest {
    pub level: LogLevel,
    pub message: Str,
    pub fields: *const KeyValue,
    pub fields_len: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CancelRequestedRequest {
    pub call_id: CallId,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CancelRequestedResponse {
    pub cancelled: bool,
}

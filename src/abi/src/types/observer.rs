use crate::{CallId, KeyValue, SessionId, Str, TurnId};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct TelemetryEvent {
    pub name: Str,
    pub timestamp_unix_ms: u64,
    pub session_id: SessionId,
    pub turn_id: TurnId,
    pub call_id: CallId,
    pub attributes: *const KeyValue,
    pub attributes_len: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct RecordBatchRequest {
    pub events: *const TelemetryEvent,
    pub events_len: usize,
}

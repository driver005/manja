use crate::{CallId, ContractId, ErrorCode, EventTopic, OptU64, SessionId, Str, TurnId, Value};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct TraceContext {
    pub trace_id: Str,
    pub span_id: Str,
    pub parent_span_id: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CallContext {
    pub session_id: SessionId,
    pub turn_id: TurnId,
    pub deadline_unix_ms: OptU64,
    pub trace: *const TraceContext,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CallRequest {
    pub id: CallId,
    pub contract: ContractId,
    pub method: Str,
    pub params: Value,
    pub context: *const CallContext,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WireError {
    pub code: ErrorCode,
    pub message: Str,
    pub retryable: bool,
    pub details: *const Value,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallResponseTag {
    Ok = 0,
    Err = 1,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub union CallResponseData {
    pub ok: Value,
    pub err: WireError,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CallResponse {
    pub tag: CallResponseTag,
    pub data: CallResponseData,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct EventEnvelope {
    pub topic: EventTopic,
    pub call_id: CallId,
    pub seq: OptU64,
    pub payload: Value,
}

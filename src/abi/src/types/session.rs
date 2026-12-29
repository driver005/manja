use crate::{EventEnvelope, SessionId, Str, TurnId};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SessionInfo {
    pub id: SessionId,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
    pub title: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SessionCreateRequest {
    pub title: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SessionCreateResponse {
    pub session: SessionInfo,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SessionLoadRequest {
    pub id: SessionId,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SessionLoadResponse {
    pub session: SessionInfo,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SessionSaveRequest {
    pub session: SessionInfo,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SessionSaveResponse {
    pub saved: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SessionListResponse {
    pub sessions: *const SessionInfo,
    pub sessions_len: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SessionResumeRequest {
    pub id: SessionId,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SessionResumeResponse {
    pub session: SessionInfo,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SessionCloseRequest {
    pub id: SessionId,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SessionCloseResponse {
    pub closed: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurnStatus {
    Pending = 0,
    Running = 1,
    Waiting = 2,
    Finished = 3,
    Failed = 4,
    Cancelled = 5,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct TurnStartRequest {
    pub session_id: SessionId,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct TurnStartResponse {
    pub turn_id: TurnId,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct TurnCancelRequest {
    pub turn_id: TurnId,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct TurnCancelResponse {
    pub cancelled: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct TurnStatusRequest {
    pub turn_id: TurnId,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct TurnStatusResponse {
    pub turn_id: TurnId,
    pub status: TurnStatus,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct TurnEventsRequest {
    pub turn_id: TurnId,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct TurnEventsResponse {
    pub events: *const EventEnvelope,
    pub events_len: usize,
}

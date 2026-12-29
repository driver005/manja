use crate::{EffectLease, OptU64, SessionId, TraceContext, TurnId};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CallInfoV1 {
    pub session_id: SessionId,
    pub turn_id: TurnId,
    pub deadline_unix_ms: OptU64,
    pub trace: *const TraceContext,
    pub effect_lease: *const EffectLease,
}

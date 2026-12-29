use crate::{Message, OptU64, SessionId, Str};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SubagentLimits {
    pub max_steps: u32,
    pub token_budget: OptU64,
    pub timeout_ms: OptU64,
    pub max_children: u32,
    pub max_depth: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SubagentWorkspaceScope {
    pub root: Str,
    pub read_only: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SubagentKnowledgeScope {
    pub namespace: Str,
    pub read_only: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SubagentModelScope {
    pub models: *const Str,
    pub models_len: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SubagentToolScope {
    pub tools: *const Str,
    pub tools_len: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SubagentSpec {
    pub task: Str,
    pub strategy: Str,
    pub model: Str,
    pub allowed_tools: *const Str,
    pub allowed_tools_len: usize,
    pub workspace_scope: SubagentWorkspaceScope,
    pub knowledge_scope: SubagentKnowledgeScope,
    pub limits: SubagentLimits,
    pub parent_session_id: SessionId,
    pub policy_profile: Str,
    pub model_scope: SubagentModelScope,
    pub tool_scope: SubagentToolScope,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SubagentHandle {
    pub id: Str,
    pub session_id: SessionId,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SubagentSpawnRequest {
    pub spec: SubagentSpec,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SubagentSpawnResponse {
    pub handle: SubagentHandle,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SubagentSendRequest {
    pub id: Str,
    pub message: Message,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SubagentSendResponse {
    pub accepted: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SubagentWaitRequest {
    pub id: Str,
    pub timeout_ms: OptU64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubagentStatus {
    Pending = 0,
    Running = 1,
    Waiting = 2,
    Finished = 3,
    Failed = 4,
    Cancelled = 5,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SubagentResult {
    pub id: Str,
    pub status: SubagentStatus,
    pub message: Message,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SubagentWaitResponse {
    pub id: Str,
    pub done: bool,
    pub result: SubagentResult,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SubagentCancelRequest {
    pub id: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SubagentCancelResponse {
    pub cancelled: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SubagentListResponse {
    pub agents: *const SubagentHandle,
    pub agents_len: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SubagentStatusRequest {
    pub id: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SubagentStatusResponse {
    pub id: Str,
    pub status: SubagentStatus,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubagentEventKind {
    Started = 0,
    Message = 1,
    Finished = 2,
    Failed = 3,
    Cancelled = 4,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SubagentEvent {
    pub subagent_id: Str,
    pub session_id: SessionId,
    pub kind: SubagentEventKind,
    pub message: *const Message,
}

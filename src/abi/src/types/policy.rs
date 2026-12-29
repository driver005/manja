use crate::{Message, OutgoingMessage, SessionId, Str, ToolCallId, TurnId, Value};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Principal {
    pub id: Str,
    pub display_name: Str,
    pub roles: *const Str,
    pub roles_len: usize,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PolicyActionTag {
    CallModel = 0,
    ExecuteTool = 1,
    ReadMemory = 2,
    WriteMemory = 3,
    ResolveContext = 4,
    SendMessage = 5,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PolicyActionCallModel {
    pub model: Str,
    pub messages: *const Message,
    pub messages_len: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PolicyActionExecuteTool {
    pub tool_call_id: ToolCallId,
    pub tool: Str,
    pub arguments: Value,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PolicyActionReadMemory {
    pub namespace: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PolicyActionWriteMemory {
    pub namespace: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PolicyActionResolveContext {
    pub query: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PolicyActionSendMessage {
    pub conversation_id: Str,
    pub message: OutgoingMessage,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub union PolicyActionData {
    pub call_model: PolicyActionCallModel,
    pub execute_tool: PolicyActionExecuteTool,
    pub read_memory: PolicyActionReadMemory,
    pub write_memory: PolicyActionWriteMemory,
    pub resolve_context: PolicyActionResolveContext,
    pub send_message: PolicyActionSendMessage,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PolicyAction {
    pub tag: PolicyActionTag,
    pub data: PolicyActionData,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PolicyRequest {
    pub action: PolicyAction,
    pub actor: *const Principal,
    pub session_id: SessionId,
    pub turn_id: TurnId,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PolicyOutcome {
    Allow = 0,
    Deny = 1,
    RequireApproval = 2,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PolicyDecision {
    pub outcome: PolicyOutcome,
    pub reason: Str,
}

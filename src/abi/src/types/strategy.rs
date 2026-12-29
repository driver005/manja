use crate::{
    Message, ModelInfo, ModelRequest, ModelResponse, SessionId, Str, ToolCall, ToolDescriptor,
    ToolExecutionResult, TurnId, Value, WireError,
};

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepOutcomeTag {
    ModelResponded = 0,
    ModelFailed = 1,
    ToolExecuted = 2,
    ToolDenied = 3,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct StepOutcomeModelResponded {
    pub response: ModelResponse,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct StepOutcomeModelFailed {
    pub error: WireError,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct StepOutcomeToolExecuted {
    pub call: ToolCall,
    pub result: ToolExecutionResult,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct StepOutcomeToolDenied {
    pub call: ToolCall,
    pub reason: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub union StepOutcomeData {
    pub model_responded: StepOutcomeModelResponded,
    pub model_failed: StepOutcomeModelFailed,
    pub tool_executed: StepOutcomeToolExecuted,
    pub tool_denied: StepOutcomeToolDenied,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct StepOutcome {
    pub tag: StepOutcomeTag,
    pub data: StepOutcomeData,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct StrategyRequest {
    pub session_id: SessionId,
    pub turn_id: TurnId,
    pub state: Value,
    pub messages: *const Message,
    pub messages_len: usize,
    pub tools: *const ToolDescriptor,
    pub tools_len: usize,
    pub models: *const ModelInfo,
    pub models_len: usize,
    pub step: u32,
    pub max_steps: u32,
    pub last_step: *const StepOutcome,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrategyDecisionTag {
    CallModel = 0,
    CallTool = 1,
    Finish = 2,
    AskUser = 3,
    Abort = 4,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct StrategyDecisionCallModel {
    pub request: ModelRequest,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct StrategyDecisionCallTool {
    pub call: ToolCall,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct StrategyDecisionFinish {
    pub final_message: Message,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct StrategyDecisionAskUser {
    pub prompt: Message,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct StrategyDecisionAbort {
    pub reason: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub union StrategyDecisionData {
    pub call_model: StrategyDecisionCallModel,
    pub call_tool: StrategyDecisionCallTool,
    pub finish: StrategyDecisionFinish,
    pub ask_user: StrategyDecisionAskUser,
    pub abort: StrategyDecisionAbort,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct StrategyDecision {
    pub tag: StrategyDecisionTag,
    pub data: StrategyDecisionData,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct StrategyResponse {
    pub state: Value,
    pub decision: StrategyDecision,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct StrategySnapshotRequest {
    pub session_id: SessionId,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct StrategySnapshotResponse {
    pub state: Value,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct StrategyRestoreRequest {
    pub session_id: SessionId,
    pub state: Value,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct StrategyRestoreResponse {
    pub restored: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct StrategyResetRequest {
    pub session_id: SessionId,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct StrategyResetResponse {
    pub reset: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct StrategyCompactRequest {
    pub session_id: SessionId,
    pub max_messages: crate::OptU32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct StrategyCompactResponse {
    pub state: Value,
    pub removed_messages: u64,
}

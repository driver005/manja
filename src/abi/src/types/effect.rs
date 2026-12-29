use crate::{
    ChannelTarget, ContractId, ExecSandboxSpec, KgEdge, KgNode, Message, OutgoingMessage, PluginId,
    Str, SubagentSpec, ToolCallId,
};

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectRequestTag {
    RunCommand = 0,
    ReadWorkspace = 1,
    WriteWorkspace = 2,
    ReadKnowledge = 3,
    WriteKnowledge = 4,
    SpawnSubagent = 5,
    SendSubagent = 6,
    CancelSubagent = 7,
    WriteMemory = 8,
    SendMessage = 9,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct EffectRunCommand {
    pub command: Str,
    pub cwd: Str,
    pub sandbox: ExecSandboxSpec,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct EffectReadWorkspace {
    pub path: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct EffectWriteWorkspace {
    pub path: Str,
    pub patch: Str,
    pub expected_version: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct EffectReadKnowledge {
    pub namespace: Str,
    pub query: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct EffectWriteKnowledge {
    pub namespace: Str,
    pub nodes: *const KgNode,
    pub nodes_len: usize,
    pub edges: *const KgEdge,
    pub edges_len: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct EffectSpawnSubagent {
    pub spec: SubagentSpec,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct EffectSendSubagent {
    pub subagent_id: Str,
    pub message: Message,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct EffectCancelSubagent {
    pub subagent_id: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct EffectWriteMemory {
    pub namespace: Str,
    pub text: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct EffectSendMessage {
    pub target: ChannelTarget,
    pub message: OutgoingMessage,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub union EffectRequestData {
    pub run_command: EffectRunCommand,
    pub read_workspace: EffectReadWorkspace,
    pub write_workspace: EffectWriteWorkspace,
    pub read_knowledge: EffectReadKnowledge,
    pub write_knowledge: EffectWriteKnowledge,
    pub spawn_subagent: EffectSpawnSubagent,
    pub send_subagent: EffectSendSubagent,
    pub cancel_subagent: EffectCancelSubagent,
    pub write_memory: EffectWriteMemory,
    pub send_message: EffectSendMessage,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct EffectRequest {
    pub tag: EffectRequestTag,
    pub data: EffectRequestData,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct EffectLease {
    pub id: Str,
    pub plugin_id: PluginId,
    pub contract: ContractId,
    pub method: Str,
    pub args_hash: u64,
    pub expires_at_unix_ms: u64,
    pub max_uses: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct LeaseAcquireRequest {
    pub effect: EffectRequest,
    pub origin_tool: ToolCallId,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct LeaseAcquireResponse {
    pub lease: EffectLease,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ApprovalRequest {
    pub effect: EffectRequest,
    pub prompt: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ApprovalResponse {
    pub approved: bool,
    pub reason: Str,
}

use crate::{
    ChannelOpsV1, ContextOpsV1, EmbeddingOpsV1, ExecutorOpsV1, KnowledgeOpsV1, MemoryOpsV1,
    ModelOpsV1, ObserverOpsV1, PluginOpsV1, PolicyOpsV1, SessionOpsV1, StrategyOpsV1,
    SubagentOpsV1, ToolOpsV1, TurnOpsV1, WorkspaceOpsV1,
};

unsafe extern "C" {
    pub fn plugin_ops_v1() -> *const PluginOpsV1;
    pub fn plugin_model_ops_v1() -> *const ModelOpsV1;
    pub fn plugin_embedding_ops_v1() -> *const EmbeddingOpsV1;
    pub fn plugin_tool_ops_v1() -> *const ToolOpsV1;
    pub fn plugin_memory_ops_v1() -> *const MemoryOpsV1;
    pub fn plugin_context_ops_v1() -> *const ContextOpsV1;
    pub fn plugin_channel_ops_v1() -> *const ChannelOpsV1;
    pub fn plugin_policy_ops_v1() -> *const PolicyOpsV1;
    pub fn plugin_strategy_ops_v1() -> *const StrategyOpsV1;
    pub fn plugin_observer_ops_v1() -> *const ObserverOpsV1;
    pub fn plugin_workspace_ops_v1() -> *const WorkspaceOpsV1;
    pub fn plugin_executor_ops_v1() -> *const ExecutorOpsV1;
    pub fn plugin_knowledge_ops_v1() -> *const KnowledgeOpsV1;
    pub fn plugin_subagent_ops_v1() -> *const SubagentOpsV1;
    pub fn plugin_session_ops_v1() -> *const SessionOpsV1;
    pub fn plugin_turn_ops_v1() -> *const TurnOpsV1;
}

#ifndef AGENT_ABI_H
#define AGENT_ABI_H

#pragma once

#include <stdarg.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>

typedef enum CallResponseTag {
  CallResponseTag_Ok = 0,
  CallResponseTag_Err = 1,
} CallResponseTag;

typedef enum ContentPartTag {
  ContentPartTag_Text = 0,
  ContentPartTag_Image = 1,
  ContentPartTag_Json = 2,
} ContentPartTag;

typedef enum EffectRequestTag {
  EffectRequestTag_RunCommand = 0,
  EffectRequestTag_ReadWorkspace = 1,
  EffectRequestTag_WriteWorkspace = 2,
  EffectRequestTag_ReadKnowledge = 3,
  EffectRequestTag_WriteKnowledge = 4,
  EffectRequestTag_SpawnSubagent = 5,
  EffectRequestTag_SendSubagent = 6,
  EffectRequestTag_CancelSubagent = 7,
  EffectRequestTag_WriteMemory = 8,
  EffectRequestTag_SendMessage = 9,
} EffectRequestTag;

typedef enum ExecSignal {
  ExecSignal_Interrupt = 0,
  ExecSignal_Terminate = 1,
  ExecSignal_Kill = 2,
  ExecSignal_Hangup = 3,
} ExecSignal;

typedef enum ImageSourceTag {
  ImageSourceTag_Url = 0,
  ImageSourceTag_Base64 = 1,
} ImageSourceTag;

typedef enum LogLevel {
  LogLevel_Trace = 0,
  LogLevel_Debug = 1,
  LogLevel_Info = 2,
  LogLevel_Warn = 3,
  LogLevel_Error = 4,
} LogLevel;

typedef enum PolicyActionTag {
  PolicyActionTag_CallModel = 0,
  PolicyActionTag_ExecuteTool = 1,
  PolicyActionTag_ReadMemory = 2,
  PolicyActionTag_WriteMemory = 3,
  PolicyActionTag_ResolveContext = 4,
  PolicyActionTag_SendMessage = 5,
} PolicyActionTag;

typedef enum PolicyOutcome {
  PolicyOutcome_Allow = 0,
  PolicyOutcome_Deny = 1,
  PolicyOutcome_RequireApproval = 2,
} PolicyOutcome;

typedef enum Role {
  Role_System = 0,
  Role_User = 1,
  Role_Assistant = 2,
  Role_Tool = 3,
} Role;

typedef enum StatusCode {
  StatusCode_Ok = 0,
  StatusCode_InvalidArgument = 1,
  StatusCode_NotFound = 2,
  StatusCode_PermissionDenied = 3,
  StatusCode_Cancelled = 4,
  StatusCode_DeadlineExceeded = 5,
  StatusCode_Unavailable = 6,
  StatusCode_Unsupported = 7,
  StatusCode_Internal = 8,
  StatusCode_Panic = 9,
} StatusCode;

typedef enum StepOutcomeTag {
  StepOutcomeTag_ModelResponded = 0,
  StepOutcomeTag_ModelFailed = 1,
  StepOutcomeTag_ToolExecuted = 2,
  StepOutcomeTag_ToolDenied = 3,
} StepOutcomeTag;

typedef enum StopReason {
  StopReason_EndTurn = 0,
  StopReason_ToolUse = 1,
  StopReason_MaxTokens = 2,
  StopReason_StopSequence = 3,
  StopReason_ContentFilter = 4,
  StopReason_Unknown = 5,
} StopReason;

typedef enum StrategyDecisionTag {
  StrategyDecisionTag_CallModel = 0,
  StrategyDecisionTag_CallTool = 1,
  StrategyDecisionTag_Finish = 2,
  StrategyDecisionTag_AskUser = 3,
  StrategyDecisionTag_Abort = 4,
} StrategyDecisionTag;

typedef enum SubagentStatus {
  SubagentStatus_Pending = 0,
  SubagentStatus_Running = 1,
  SubagentStatus_Waiting = 2,
  SubagentStatus_Finished = 3,
  SubagentStatus_Failed = 4,
  SubagentStatus_Cancelled = 5,
} SubagentStatus;

typedef enum TurnStatus {
  TurnStatus_Pending = 0,
  TurnStatus_Running = 1,
  TurnStatus_Waiting = 2,
  TurnStatus_Finished = 3,
  TurnStatus_Failed = 4,
  TurnStatus_Cancelled = 5,
} TurnStatus;

typedef enum ValueTag {
  ValueTag_Null = 0,
  ValueTag_Bool = 1,
  ValueTag_I64 = 2,
  ValueTag_F64 = 3,
  ValueTag_String = 4,
  ValueTag_Array = 5,
  ValueTag_Object = 6,
} ValueTag;

typedef void *(*AllocFn)(void *host_context, uintptr_t size, uintptr_t align);

typedef void (*FreeFn)(void *host_context, void *ptr, uintptr_t size, uintptr_t align);

typedef struct Str {
  const uint8_t *ptr;
  uintptr_t len;
} Str;

typedef struct ValueArray {
  const struct Value *items;
  uintptr_t len;
} ValueArray;

typedef struct KeyValue {
  struct Str key;
  const struct Value *value;
} KeyValue;

typedef struct ValueObject {
  const struct KeyValue *entries;
  uintptr_t len;
} ValueObject;

typedef union ValueData {
  bool boolean;
  int64_t integer;
  double number;
  struct Str string;
  struct ValueArray array;
  struct ValueObject object;
} ValueData;

typedef struct Value {
  enum ValueTag tag;
  union ValueData data;
} Value;

typedef struct Status {
  enum StatusCode code;
  struct Str message;
  bool retryable;
  const struct Value *details;
} Status;

typedef void (*SetStatusFn)(struct Status *status, enum StatusCode code, struct Str message);

typedef struct CallId {
  struct Str value;
} CallId;

typedef struct ContractId {
  struct Str value;
} ContractId;

typedef struct SessionId {
  struct Str value;
} SessionId;

typedef struct TurnId {
  struct Str value;
} TurnId;

typedef struct OptU64 {
  bool present;
  uint64_t value;
} OptU64;

typedef struct TraceContext {
  struct Str trace_id;
  struct Str span_id;
  struct Str parent_span_id;
} TraceContext;

typedef struct CallContext {
  struct SessionId session_id;
  struct TurnId turn_id;
  struct OptU64 deadline_unix_ms;
  const struct TraceContext *trace;
} CallContext;

typedef struct CallRequest {
  struct CallId id;
  struct ContractId contract;
  struct Str method;
  struct Value params;
  const struct CallContext *context;
} CallRequest;

typedef struct ErrorCode {
  struct Str value;
} ErrorCode;

typedef struct WireError {
  struct ErrorCode code;
  struct Str message;
  bool retryable;
  const struct Value *details;
} WireError;

typedef union CallResponseData {
  struct Value ok;
  struct WireError err;
} CallResponseData;

typedef struct CallResponse {
  enum CallResponseTag tag;
  union CallResponseData data;
} CallResponse;

typedef void (*InvokeFn)(void *host_context,
                         const struct CallRequest *request,
                         struct CallResponse *out_response,
                         struct Status *status);

typedef struct EventTopic {
  struct Str value;
} EventTopic;

typedef struct EventEnvelope {
  struct EventTopic topic;
  struct CallId call_id;
  struct OptU64 seq;
  struct Value payload;
} EventEnvelope;

typedef void (*PublishFn)(void *host_context,
                          const struct EventEnvelope *event,
                          struct Status *status);

typedef struct ExecSandboxSpec {
  struct Str filesystem;
  struct Str network;
  struct Str writable;
  struct OptU64 max_memory_bytes;
  struct OptU64 max_cpu_ms;
  struct OptU64 max_output_bytes;
  bool allow_process_spawn;
} ExecSandboxSpec;

typedef struct EffectRunCommand {
  struct Str command;
  struct Str cwd;
  struct ExecSandboxSpec sandbox;
} EffectRunCommand;

typedef struct EffectReadWorkspace {
  struct Str path;
} EffectReadWorkspace;

typedef struct EffectWriteWorkspace {
  struct Str path;
  struct Str patch;
  struct Str expected_version;
} EffectWriteWorkspace;

typedef struct EffectReadKnowledge {
  struct Str namespace_;
  struct Str query;
} EffectReadKnowledge;

typedef struct KgNode {
  struct Str id;
  struct Str kind;
  const struct KeyValue *properties;
  uintptr_t properties_len;
  struct Str namespace_;
  struct Str provenance;
} KgNode;

typedef struct KgEdge {
  struct Str id;
  struct Str from;
  struct Str to;
  struct Str relation;
  const struct KeyValue *properties;
  uintptr_t properties_len;
  struct Str namespace_;
  struct Str provenance;
} KgEdge;

typedef struct EffectWriteKnowledge {
  struct Str namespace_;
  const struct KgNode *nodes;
  uintptr_t nodes_len;
  const struct KgEdge *edges;
  uintptr_t edges_len;
} EffectWriteKnowledge;

typedef struct SubagentWorkspaceScope {
  struct Str root;
  bool read_only;
} SubagentWorkspaceScope;

typedef struct SubagentKnowledgeScope {
  struct Str namespace_;
  bool read_only;
} SubagentKnowledgeScope;

typedef struct SubagentLimits {
  uint32_t max_steps;
  struct OptU64 token_budget;
  struct OptU64 timeout_ms;
  uint32_t max_children;
  uint32_t max_depth;
} SubagentLimits;

typedef struct SubagentModelScope {
  const struct Str *models;
  uintptr_t models_len;
} SubagentModelScope;

typedef struct SubagentToolScope {
  const struct Str *tools;
  uintptr_t tools_len;
} SubagentToolScope;

typedef struct SubagentSpec {
  struct Str task;
  struct Str strategy;
  struct Str model;
  const struct Str *allowed_tools;
  uintptr_t allowed_tools_len;
  struct SubagentWorkspaceScope workspace_scope;
  struct SubagentKnowledgeScope knowledge_scope;
  struct SubagentLimits limits;
  struct SessionId parent_session_id;
  struct Str policy_profile;
  struct SubagentModelScope model_scope;
  struct SubagentToolScope tool_scope;
} SubagentSpec;

typedef struct EffectSpawnSubagent {
  struct SubagentSpec spec;
} EffectSpawnSubagent;

typedef struct ContentPartText {
  struct Str text;
} ContentPartText;

typedef struct ImageSourceUrl {
  struct Str url;
} ImageSourceUrl;

typedef struct ImageSourceBase64 {
  struct Str media_type;
  struct Str data;
} ImageSourceBase64;

typedef union ImageSourceData {
  struct ImageSourceUrl url;
  struct ImageSourceBase64 base64;
} ImageSourceData;

typedef struct ImageSource {
  enum ImageSourceTag tag;
  union ImageSourceData data;
} ImageSource;

typedef struct ContentPartImage {
  struct ImageSource source;
} ContentPartImage;

typedef struct ContentPartJson {
  struct Value value;
} ContentPartJson;

typedef union ContentPartData {
  struct ContentPartText text;
  struct ContentPartImage image;
  struct ContentPartJson json;
} ContentPartData;

typedef struct ContentPart {
  enum ContentPartTag tag;
  union ContentPartData data;
} ContentPart;

typedef struct ToolCallId {
  struct Str value;
} ToolCallId;

typedef struct ToolCall {
  struct ToolCallId id;
  struct Str name;
  struct Value arguments;
} ToolCall;

typedef struct Message {
  enum Role role;
  const struct ContentPart *content;
  uintptr_t content_len;
  const struct ToolCall *tool_calls;
  uintptr_t tool_calls_len;
  struct ToolCallId tool_call_id;
  struct Str name;
} Message;

typedef struct EffectSendSubagent {
  struct Str subagent_id;
  struct Message message;
} EffectSendSubagent;

typedef struct EffectCancelSubagent {
  struct Str subagent_id;
} EffectCancelSubagent;

typedef struct EffectWriteMemory {
  struct Str namespace_;
  struct Str text;
} EffectWriteMemory;

typedef struct ChannelTarget {
  struct Str conversation_id;
  struct Str thread_id;
} ChannelTarget;

typedef struct OutgoingMessage {
  const struct ContentPart *content;
  uintptr_t content_len;
} OutgoingMessage;

typedef struct EffectSendMessage {
  struct ChannelTarget target;
  struct OutgoingMessage message;
} EffectSendMessage;

typedef union EffectRequestData {
  struct EffectRunCommand run_command;
  struct EffectReadWorkspace read_workspace;
  struct EffectWriteWorkspace write_workspace;
  struct EffectReadKnowledge read_knowledge;
  struct EffectWriteKnowledge write_knowledge;
  struct EffectSpawnSubagent spawn_subagent;
  struct EffectSendSubagent send_subagent;
  struct EffectCancelSubagent cancel_subagent;
  struct EffectWriteMemory write_memory;
  struct EffectSendMessage send_message;
} EffectRequestData;

typedef struct EffectRequest {
  enum EffectRequestTag tag;
  union EffectRequestData data;
} EffectRequest;

typedef struct LeaseAcquireRequest {
  struct EffectRequest effect;
  struct ToolCallId origin_tool;
} LeaseAcquireRequest;

typedef struct PluginId {
  struct Str value;
} PluginId;

typedef struct EffectLease {
  struct Str id;
  struct PluginId plugin_id;
  struct ContractId contract;
  struct Str method;
  uint64_t args_hash;
  uint64_t expires_at_unix_ms;
  uint32_t max_uses;
} EffectLease;

typedef struct LeaseAcquireResponse {
  struct EffectLease lease;
} LeaseAcquireResponse;

typedef void (*LeaseAcquireFn)(void *host_context,
                               const struct LeaseAcquireRequest *request,
                               struct LeaseAcquireResponse *out_response,
                               struct Status *status);

typedef struct SubagentSpawnRequest {
  struct SubagentSpec spec;
} SubagentSpawnRequest;

typedef struct SubagentHandle {
  struct Str id;
  struct SessionId session_id;
} SubagentHandle;

typedef struct SubagentSpawnResponse {
  struct SubagentHandle handle;
} SubagentSpawnResponse;

typedef void (*SessionSpawnFn)(void *host_context,
                               const struct SubagentSpawnRequest *request,
                               struct SubagentSpawnResponse *out_response,
                               struct Status *status);

typedef bool (*CancelRequestedFn)(void *host_context, struct CallId call_id);

typedef struct ApprovalRequest {
  struct EffectRequest effect;
  struct Str prompt;
} ApprovalRequest;

typedef struct ApprovalResponse {
  bool approved;
  struct Str reason;
} ApprovalResponse;

typedef void (*RequestApprovalFn)(void *host_context,
                                  const struct ApprovalRequest *request,
                                  struct ApprovalResponse *out_response,
                                  struct Status *status);

typedef void (*GetConfigFn)(void *host_context,
                            struct Str key,
                            struct Value *out_value,
                            struct Status *status);

typedef uint64_t (*NowUnixMsFn)(void *host_context);

typedef struct LogRequest {
  enum LogLevel level;
  struct Str message;
  const struct KeyValue *fields;
  uintptr_t fields_len;
} LogRequest;

typedef void (*LogFn)(void *host_context, const struct LogRequest *request, struct Status *status);

typedef struct HostOpsV1 {
  uint32_t struct_size;
  uint32_t abi_major;
  uint32_t abi_minor;
  void *host_context;
  AllocFn alloc;
  FreeFn free;
  SetStatusFn set_status;
  InvokeFn invoke;
  PublishFn publish;
  LeaseAcquireFn lease_acquire;
  SessionSpawnFn session_spawn;
  CancelRequestedFn cancel_requested;
  RequestApprovalFn request_approval;
  GetConfigFn get_config;
  NowUnixMsFn now_unix_ms;
  LogFn log;
} HostOpsV1;

typedef struct Version {
  uint32_t major;
  uint32_t minor;
  uint32_t patch;
  struct Str pre;
  struct Str build;
} Version;

typedef struct ContractDescriptor {
  struct ContractId id;
  const struct Str *methods;
  uintptr_t methods_len;
} ContractDescriptor;

typedef struct PluginDescriptor {
  struct Str schema;
  struct PluginId id;
  struct Version version;
  struct Str display_name;
  struct Str description;
  const struct ContractDescriptor *contracts;
  uintptr_t contracts_len;
  const struct Value *config_schema;
} PluginDescriptor;

typedef void (*DescribeFn)(const struct HostOpsV1 *host,
                           struct PluginDescriptor *out_descriptor,
                           struct Status *status);

typedef void (*CreateFn)(const struct HostOpsV1 *host,
                         const struct Value *config,
                         void **out_plugin,
                         struct Status *status);

typedef void (*DestroyFn)(void *plugin);

typedef struct PluginOpsV1 {
  uint32_t struct_size;
  uint32_t abi_major;
  uint32_t abi_minor;
  DescribeFn describe;
  CreateFn create;
  DestroyFn destroy;
} PluginOpsV1;

typedef struct ToolDefinition {
  struct Str name;
  struct Str description;
  struct Value input_schema;
} ToolDefinition;

typedef struct OptF32 {
  bool present;
  float value;
} OptF32;

typedef struct OptU32 {
  bool present;
  uint32_t value;
} OptU32;

typedef struct OptI64 {
  bool present;
  int64_t value;
} OptI64;

typedef struct GenerationParams {
  struct OptF32 temperature;
  struct OptF32 top_p;
  struct OptU32 max_output_tokens;
  const struct Str *stop_sequences;
  uintptr_t stop_sequences_len;
  struct OptI64 seed;
  const struct KeyValue *extra;
  uintptr_t extra_len;
} GenerationParams;

typedef struct ModelRequest {
  struct Str model;
  const struct Message *messages;
  uintptr_t messages_len;
  const struct ToolDefinition *tools;
  uintptr_t tools_len;
  struct GenerationParams params;
} ModelRequest;

typedef struct Usage {
  uint64_t input_tokens;
  uint64_t output_tokens;
  struct OptU64 cache_read_input_tokens;
  struct OptU64 cache_creation_input_tokens;
} Usage;

typedef struct ModelResponse {
  struct Message message;
  enum StopReason stop_reason;
  const struct Usage *usage;
} ModelResponse;

typedef struct CallInfoV1 {
  struct SessionId session_id;
  struct TurnId turn_id;
  struct OptU64 deadline_unix_ms;
  const struct TraceContext *trace;
  const struct EffectLease *effect_lease;
} CallInfoV1;

typedef void (*ModelGenerateFn)(void *plugin,
                                const struct ModelRequest *request,
                                struct ModelResponse *out_response,
                                const struct CallInfoV1 *call,
                                struct Status *status);

typedef struct ModelInfo {
  struct Str id;
  struct Str display_name;
  struct OptU32 context_window;
  struct OptU32 max_output_tokens;
  bool supports_tools;
  bool supports_images;
  bool supports_reasoning;
} ModelInfo;

typedef struct ListModelsResponse {
  const struct ModelInfo *models;
  uintptr_t models_len;
} ListModelsResponse;

typedef void (*ModelListModelsFn)(void *plugin,
                                  struct ListModelsResponse *out_response,
                                  const struct CallInfoV1 *call,
                                  struct Status *status);

typedef struct ModelOpsV1 {
  uint32_t struct_size;
  uint32_t abi_major;
  uint32_t abi_minor;
  DescribeFn describe;
  CreateFn create;
  DestroyFn destroy;
  ModelGenerateFn generate;
  ModelListModelsFn list_models;
} ModelOpsV1;

typedef struct EmbedRequest {
  struct Str model;
  const struct Str *inputs;
  uintptr_t inputs_len;
} EmbedRequest;

typedef struct FloatSlice {
  const float *ptr;
  uintptr_t len;
} FloatSlice;

typedef struct EmbedResponse {
  const struct FloatSlice *embeddings;
  uintptr_t embeddings_len;
  const struct Usage *usage;
} EmbedResponse;

typedef void (*EmbeddingEmbedFn)(void *plugin,
                                 const struct EmbedRequest *request,
                                 struct EmbedResponse *out_response,
                                 const struct CallInfoV1 *call,
                                 struct Status *status);

typedef struct EmbeddingOpsV1 {
  uint32_t struct_size;
  uint32_t abi_major;
  uint32_t abi_minor;
  DescribeFn describe;
  CreateFn create;
  DestroyFn destroy;
  EmbeddingEmbedFn embed;
} EmbeddingOpsV1;

typedef struct ToolAnnotations {
  bool read_only;
  bool destructive;
  bool idempotent;
  bool open_world;
} ToolAnnotations;

typedef struct ToolDescriptor {
  struct Str name;
  struct Str description;
  struct Value input_schema;
  const struct Value *output_schema;
  const struct ToolAnnotations *annotations;
} ToolDescriptor;

typedef struct ListToolsResponse {
  const struct ToolDescriptor *tools;
  uintptr_t tools_len;
} ListToolsResponse;

typedef void (*ToolListFn)(void *plugin,
                           struct ListToolsResponse *out_response,
                           const struct CallInfoV1 *call,
                           struct Status *status);

typedef struct ExecuteToolRequest {
  struct ToolCallId tool_call_id;
  struct Str tool;
  struct Value arguments;
} ExecuteToolRequest;

typedef struct ToolExecutionResult {
  const struct ContentPart *content;
  uintptr_t content_len;
  bool is_error;
  const struct Value *structured;
} ToolExecutionResult;

typedef void (*ToolExecuteFn)(void *plugin,
                              const struct ExecuteToolRequest *request,
                              struct ToolExecutionResult *out_response,
                              const struct CallInfoV1 *call,
                              struct Status *status);

typedef struct ToolOpsV1 {
  uint32_t struct_size;
  uint32_t abi_major;
  uint32_t abi_minor;
  DescribeFn describe;
  CreateFn create;
  DestroyFn destroy;
  ToolListFn list;
  ToolExecuteFn execute;
} ToolOpsV1;

typedef struct MemoryPutRequest {
  struct Str namespace_;
  struct Str id;
  struct Str text;
  const struct KeyValue *metadata;
  uintptr_t metadata_len;
} MemoryPutRequest;

typedef struct MemoryPutResponse {
  struct Str id;
} MemoryPutResponse;

typedef void (*MemoryPutFn)(void *plugin,
                            const struct MemoryPutRequest *request,
                            struct MemoryPutResponse *out_response,
                            const struct CallInfoV1 *call,
                            struct Status *status);

typedef struct MemoryGetRequest {
  struct Str namespace_;
  struct Str id;
} MemoryGetRequest;

typedef struct MemoryRecord {
  struct Str namespace_;
  struct Str id;
  struct Str text;
  const struct KeyValue *metadata;
  uintptr_t metadata_len;
} MemoryRecord;

typedef struct MemoryGetResponse {
  const struct MemoryRecord *record;
} MemoryGetResponse;

typedef void (*MemoryGetFn)(void *plugin,
                            const struct MemoryGetRequest *request,
                            struct MemoryGetResponse *out_response,
                            const struct CallInfoV1 *call,
                            struct Status *status);

typedef struct MemoryQueryRequest {
  struct Str namespace_;
  struct Str query;
  struct OptU32 limit;
} MemoryQueryRequest;

typedef struct MemoryHit {
  struct MemoryRecord record;
  struct OptF32 score;
} MemoryHit;

typedef struct MemoryQueryResponse {
  const struct MemoryHit *hits;
  uintptr_t hits_len;
} MemoryQueryResponse;

typedef void (*MemoryQueryFn)(void *plugin,
                              const struct MemoryQueryRequest *request,
                              struct MemoryQueryResponse *out_response,
                              const struct CallInfoV1 *call,
                              struct Status *status);

typedef struct MemoryDeleteRequest {
  struct Str namespace_;
  struct Str id;
} MemoryDeleteRequest;

typedef struct MemoryDeleteResponse {
  bool deleted;
} MemoryDeleteResponse;

typedef void (*MemoryDeleteFn)(void *plugin,
                               const struct MemoryDeleteRequest *request,
                               struct MemoryDeleteResponse *out_response,
                               const struct CallInfoV1 *call,
                               struct Status *status);

typedef struct MemoryOpsV1 {
  uint32_t struct_size;
  uint32_t abi_major;
  uint32_t abi_minor;
  DescribeFn describe;
  CreateFn create;
  DestroyFn destroy;
  MemoryPutFn put;
  MemoryGetFn get;
  MemoryQueryFn query;
  MemoryDeleteFn delete_;
} MemoryOpsV1;

typedef struct ContextRequest {
  struct Str query;
  struct OptU32 token_budget;
  struct OptU32 limit;
} ContextRequest;

typedef struct ContextItem {
  struct Str id;
  struct Str title;
  struct Str content;
  struct Str source;
  struct OptF32 score;
  const struct KeyValue *metadata;
  uintptr_t metadata_len;
} ContextItem;

typedef struct ContextResponse {
  const struct ContextItem *items;
  uintptr_t items_len;
} ContextResponse;

typedef void (*ContextResolveFn)(void *plugin,
                                 const struct ContextRequest *request,
                                 struct ContextResponse *out_response,
                                 const struct CallInfoV1 *call,
                                 struct Status *status);

typedef struct ContextOpsV1 {
  uint32_t struct_size;
  uint32_t abi_major;
  uint32_t abi_minor;
  DescribeFn describe;
  CreateFn create;
  DestroyFn destroy;
  ContextResolveFn resolve;
} ContextOpsV1;

typedef struct SendMessageRequest {
  struct ChannelTarget target;
  struct OutgoingMessage message;
} SendMessageRequest;

typedef struct SendMessageResponse {
  struct Str message_id;
} SendMessageResponse;

typedef void (*ChannelSendFn)(void *plugin,
                              const struct SendMessageRequest *request,
                              struct SendMessageResponse *out_response,
                              const struct CallInfoV1 *call,
                              struct Status *status);

typedef struct ChannelOpsV1 {
  uint32_t struct_size;
  uint32_t abi_major;
  uint32_t abi_minor;
  DescribeFn describe;
  CreateFn create;
  DestroyFn destroy;
  ChannelSendFn send;
} ChannelOpsV1;

typedef struct PolicyActionCallModel {
  struct Str model;
  const struct Message *messages;
  uintptr_t messages_len;
} PolicyActionCallModel;

typedef struct PolicyActionExecuteTool {
  struct ToolCallId tool_call_id;
  struct Str tool;
  struct Value arguments;
} PolicyActionExecuteTool;

typedef struct PolicyActionReadMemory {
  struct Str namespace_;
} PolicyActionReadMemory;

typedef struct PolicyActionWriteMemory {
  struct Str namespace_;
} PolicyActionWriteMemory;

typedef struct PolicyActionResolveContext {
  struct Str query;
} PolicyActionResolveContext;

typedef struct PolicyActionSendMessage {
  struct Str conversation_id;
  struct OutgoingMessage message;
} PolicyActionSendMessage;

typedef union PolicyActionData {
  struct PolicyActionCallModel call_model;
  struct PolicyActionExecuteTool execute_tool;
  struct PolicyActionReadMemory read_memory;
  struct PolicyActionWriteMemory write_memory;
  struct PolicyActionResolveContext resolve_context;
  struct PolicyActionSendMessage send_message;
} PolicyActionData;

typedef struct PolicyAction {
  enum PolicyActionTag tag;
  union PolicyActionData data;
} PolicyAction;

typedef struct Principal {
  struct Str id;
  struct Str display_name;
  const struct Str *roles;
  uintptr_t roles_len;
} Principal;

typedef struct PolicyRequest {
  struct PolicyAction action;
  const struct Principal *actor;
  struct SessionId session_id;
  struct TurnId turn_id;
} PolicyRequest;

typedef struct PolicyDecision {
  enum PolicyOutcome outcome;
  struct Str reason;
} PolicyDecision;

typedef void (*PolicyEvaluateFn)(void *plugin,
                                 const struct PolicyRequest *request,
                                 struct PolicyDecision *out_response,
                                 const struct CallInfoV1 *call,
                                 struct Status *status);

typedef struct PolicyOpsV1 {
  uint32_t struct_size;
  uint32_t abi_major;
  uint32_t abi_minor;
  DescribeFn describe;
  CreateFn create;
  DestroyFn destroy;
  PolicyEvaluateFn evaluate;
} PolicyOpsV1;

typedef struct StepOutcomeModelResponded {
  struct ModelResponse response;
} StepOutcomeModelResponded;

typedef struct StepOutcomeModelFailed {
  struct WireError error;
} StepOutcomeModelFailed;

typedef struct StepOutcomeToolExecuted {
  struct ToolCall call;
  struct ToolExecutionResult result;
} StepOutcomeToolExecuted;

typedef struct StepOutcomeToolDenied {
  struct ToolCall call;
  struct Str reason;
} StepOutcomeToolDenied;

typedef union StepOutcomeData {
  struct StepOutcomeModelResponded model_responded;
  struct StepOutcomeModelFailed model_failed;
  struct StepOutcomeToolExecuted tool_executed;
  struct StepOutcomeToolDenied tool_denied;
} StepOutcomeData;

typedef struct StepOutcome {
  enum StepOutcomeTag tag;
  union StepOutcomeData data;
} StepOutcome;

typedef struct StrategyRequest {
  struct SessionId session_id;
  struct TurnId turn_id;
  struct Value state;
  const struct Message *messages;
  uintptr_t messages_len;
  const struct ToolDescriptor *tools;
  uintptr_t tools_len;
  const struct ModelInfo *models;
  uintptr_t models_len;
  uint32_t step;
  uint32_t max_steps;
  const struct StepOutcome *last_step;
} StrategyRequest;

typedef struct StrategyDecisionCallModel {
  struct ModelRequest request;
} StrategyDecisionCallModel;

typedef struct StrategyDecisionCallTool {
  struct ToolCall call;
} StrategyDecisionCallTool;

typedef struct StrategyDecisionFinish {
  struct Message final_message;
} StrategyDecisionFinish;

typedef struct StrategyDecisionAskUser {
  struct Message prompt;
} StrategyDecisionAskUser;

typedef struct StrategyDecisionAbort {
  struct Str reason;
} StrategyDecisionAbort;

typedef union StrategyDecisionData {
  struct StrategyDecisionCallModel call_model;
  struct StrategyDecisionCallTool call_tool;
  struct StrategyDecisionFinish finish;
  struct StrategyDecisionAskUser ask_user;
  struct StrategyDecisionAbort abort;
} StrategyDecisionData;

typedef struct StrategyDecision {
  enum StrategyDecisionTag tag;
  union StrategyDecisionData data;
} StrategyDecision;

typedef struct StrategyResponse {
  struct Value state;
  struct StrategyDecision decision;
} StrategyResponse;

typedef void (*StrategyDecideFn)(void *plugin,
                                 const struct StrategyRequest *request,
                                 struct StrategyResponse *out_response,
                                 const struct CallInfoV1 *call,
                                 struct Status *status);

typedef struct StrategySnapshotRequest {
  struct SessionId session_id;
} StrategySnapshotRequest;

typedef struct StrategySnapshotResponse {
  struct Value state;
} StrategySnapshotResponse;

typedef void (*StrategySnapshotFn)(void *plugin,
                                   const struct StrategySnapshotRequest *request,
                                   struct StrategySnapshotResponse *out_response,
                                   const struct CallInfoV1 *call,
                                   struct Status *status);

typedef struct StrategyRestoreRequest {
  struct SessionId session_id;
  struct Value state;
} StrategyRestoreRequest;

typedef struct StrategyRestoreResponse {
  bool restored;
} StrategyRestoreResponse;

typedef void (*StrategyRestoreFn)(void *plugin,
                                  const struct StrategyRestoreRequest *request,
                                  struct StrategyRestoreResponse *out_response,
                                  const struct CallInfoV1 *call,
                                  struct Status *status);

typedef struct StrategyResetRequest {
  struct SessionId session_id;
} StrategyResetRequest;

typedef struct StrategyResetResponse {
  bool reset;
} StrategyResetResponse;

typedef void (*StrategyResetFn)(void *plugin,
                                const struct StrategyResetRequest *request,
                                struct StrategyResetResponse *out_response,
                                const struct CallInfoV1 *call,
                                struct Status *status);

typedef struct StrategyCompactRequest {
  struct SessionId session_id;
  struct OptU32 max_messages;
} StrategyCompactRequest;

typedef struct StrategyCompactResponse {
  struct Value state;
  uint64_t removed_messages;
} StrategyCompactResponse;

typedef void (*StrategyCompactFn)(void *plugin,
                                  const struct StrategyCompactRequest *request,
                                  struct StrategyCompactResponse *out_response,
                                  const struct CallInfoV1 *call,
                                  struct Status *status);

typedef struct StrategyOpsV1 {
  uint32_t struct_size;
  uint32_t abi_major;
  uint32_t abi_minor;
  DescribeFn describe;
  CreateFn create;
  DestroyFn destroy;
  StrategyDecideFn decide;
  StrategySnapshotFn snapshot;
  StrategyRestoreFn restore;
  StrategyResetFn reset;
  StrategyCompactFn compact;
} StrategyOpsV1;

typedef struct TelemetryEvent {
  struct Str name;
  uint64_t timestamp_unix_ms;
  struct SessionId session_id;
  struct TurnId turn_id;
  struct CallId call_id;
  const struct KeyValue *attributes;
  uintptr_t attributes_len;
} TelemetryEvent;

typedef struct RecordBatchRequest {
  const struct TelemetryEvent *events;
  uintptr_t events_len;
} RecordBatchRequest;

typedef void (*ObserverRecordBatchFn)(void *plugin,
                                      const struct RecordBatchRequest *request,
                                      const struct CallInfoV1 *call,
                                      struct Status *status);

typedef struct ObserverOpsV1 {
  uint32_t struct_size;
  uint32_t abi_major;
  uint32_t abi_minor;
  DescribeFn describe;
  CreateFn create;
  DestroyFn destroy;
  ObserverRecordBatchFn record_batch;
} ObserverOpsV1;

typedef struct WorkspaceStatRequest {
  struct Str path;
} WorkspaceStatRequest;

typedef struct WorkspaceStatResponse {
  struct Str path;
  bool exists;
  struct OptU64 size;
  struct Str version;
} WorkspaceStatResponse;

typedef void (*WorkspaceStatFn)(void *plugin,
                                const struct WorkspaceStatRequest *request,
                                struct WorkspaceStatResponse *out_response,
                                const struct CallInfoV1 *call,
                                struct Status *status);

typedef struct WorkspaceReadRequest {
  struct Str path;
} WorkspaceReadRequest;

typedef struct WorkspaceReadResponse {
  struct Str path;
  struct Str content;
  struct Str version;
} WorkspaceReadResponse;

typedef void (*WorkspaceReadFn)(void *plugin,
                                const struct WorkspaceReadRequest *request,
                                struct WorkspaceReadResponse *out_response,
                                const struct CallInfoV1 *call,
                                struct Status *status);

typedef struct WorkspaceListRequest {
  struct Str root;
} WorkspaceListRequest;

typedef struct WorkspaceEntry {
  struct Str path;
  struct Str kind;
} WorkspaceEntry;

typedef struct WorkspaceListResponse {
  const struct WorkspaceEntry *entries;
  uintptr_t entries_len;
} WorkspaceListResponse;

typedef void (*WorkspaceListFn)(void *plugin,
                                const struct WorkspaceListRequest *request,
                                struct WorkspaceListResponse *out_response,
                                const struct CallInfoV1 *call,
                                struct Status *status);

typedef struct WorkspaceSearchRequest {
  struct Str root;
  struct Str query;
  struct OptU32 limit;
} WorkspaceSearchRequest;

typedef struct WorkspaceSearchResponse {
  const struct WorkspaceEntry *entries;
  uintptr_t entries_len;
} WorkspaceSearchResponse;

typedef void (*WorkspaceSearchFn)(void *plugin,
                                  const struct WorkspaceSearchRequest *request,
                                  struct WorkspaceSearchResponse *out_response,
                                  const struct CallInfoV1 *call,
                                  struct Status *status);

typedef struct WorkspaceApplyPatchRequest {
  struct Str path;
  struct Str patch;
  struct Str expected_version;
} WorkspaceApplyPatchRequest;

typedef struct WorkspaceApplyPatchResponse {
  struct Str path;
  struct Str version;
} WorkspaceApplyPatchResponse;

typedef void (*WorkspaceApplyPatchFn)(void *plugin,
                                      const struct WorkspaceApplyPatchRequest *request,
                                      struct WorkspaceApplyPatchResponse *out_response,
                                      const struct CallInfoV1 *call,
                                      struct Status *status);

typedef struct WorkspaceWriteRequest {
  struct Str path;
  struct Str content;
  struct Str expected_version;
} WorkspaceWriteRequest;

typedef struct WorkspaceWriteResponse {
  struct Str path;
  struct Str version;
} WorkspaceWriteResponse;

typedef void (*WorkspaceWriteFn)(void *plugin,
                                 const struct WorkspaceWriteRequest *request,
                                 struct WorkspaceWriteResponse *out_response,
                                 const struct CallInfoV1 *call,
                                 struct Status *status);

typedef struct WorkspaceRevertRequest {
  struct Str path;
  struct Str version;
} WorkspaceRevertRequest;

typedef struct WorkspaceRevertResponse {
  struct Str path;
  struct Str version;
} WorkspaceRevertResponse;

typedef void (*WorkspaceRevertFn)(void *plugin,
                                  const struct WorkspaceRevertRequest *request,
                                  struct WorkspaceRevertResponse *out_response,
                                  const struct CallInfoV1 *call,
                                  struct Status *status);

typedef struct WorkspaceMkdirRequest {
  struct Str path;
} WorkspaceMkdirRequest;

typedef struct WorkspaceMkdirResponse {
  struct Str path;
  bool created;
} WorkspaceMkdirResponse;

typedef void (*WorkspaceMkdirFn)(void *plugin,
                                 const struct WorkspaceMkdirRequest *request,
                                 struct WorkspaceMkdirResponse *out_response,
                                 const struct CallInfoV1 *call,
                                 struct Status *status);

typedef struct WorkspaceDeleteRequest {
  struct Str path;
} WorkspaceDeleteRequest;

typedef struct WorkspaceDeleteResponse {
  bool deleted;
} WorkspaceDeleteResponse;

typedef void (*WorkspaceDeleteFn)(void *plugin,
                                  const struct WorkspaceDeleteRequest *request,
                                  struct WorkspaceDeleteResponse *out_response,
                                  const struct CallInfoV1 *call,
                                  struct Status *status);

typedef struct WorkspaceRenameRequest {
  struct Str from;
  struct Str to;
} WorkspaceRenameRequest;

typedef struct WorkspaceRenameResponse {
  struct Str from;
  struct Str to;
  bool renamed;
} WorkspaceRenameResponse;

typedef void (*WorkspaceRenameFn)(void *plugin,
                                  const struct WorkspaceRenameRequest *request,
                                  struct WorkspaceRenameResponse *out_response,
                                  const struct CallInfoV1 *call,
                                  struct Status *status);

typedef struct WorkspaceCopyRequest {
  struct Str from;
  struct Str to;
} WorkspaceCopyRequest;

typedef struct WorkspaceCopyResponse {
  struct Str from;
  struct Str to;
  bool copied;
} WorkspaceCopyResponse;

typedef void (*WorkspaceCopyFn)(void *plugin,
                                const struct WorkspaceCopyRequest *request,
                                struct WorkspaceCopyResponse *out_response,
                                const struct CallInfoV1 *call,
                                struct Status *status);

typedef struct WorkspaceDiffRequest {
  struct Str path;
  struct Str base;
} WorkspaceDiffRequest;

typedef struct WorkspaceDiffResponse {
  struct Str path;
  struct Str diff;
} WorkspaceDiffResponse;

typedef void (*WorkspaceDiffFn)(void *plugin,
                                const struct WorkspaceDiffRequest *request,
                                struct WorkspaceDiffResponse *out_response,
                                const struct CallInfoV1 *call,
                                struct Status *status);

typedef struct WorkspaceWatchStartRequest {
  struct Str root;
} WorkspaceWatchStartRequest;

typedef struct WorkspaceWatchStartResponse {
  struct Str watch_id;
} WorkspaceWatchStartResponse;

typedef void (*WorkspaceWatchStartFn)(void *plugin,
                                      const struct WorkspaceWatchStartRequest *request,
                                      struct WorkspaceWatchStartResponse *out_response,
                                      const struct CallInfoV1 *call,
                                      struct Status *status);

typedef struct WorkspaceWatchStopRequest {
  struct Str watch_id;
} WorkspaceWatchStopRequest;

typedef struct WorkspaceWatchStopResponse {
  bool stopped;
} WorkspaceWatchStopResponse;

typedef void (*WorkspaceWatchStopFn)(void *plugin,
                                     const struct WorkspaceWatchStopRequest *request,
                                     struct WorkspaceWatchStopResponse *out_response,
                                     const struct CallInfoV1 *call,
                                     struct Status *status);

typedef struct WorkspaceOpsV1 {
  uint32_t struct_size;
  uint32_t abi_major;
  uint32_t abi_minor;
  DescribeFn describe;
  CreateFn create;
  DestroyFn destroy;
  WorkspaceStatFn stat;
  WorkspaceReadFn read;
  WorkspaceListFn list;
  WorkspaceSearchFn search;
  WorkspaceApplyPatchFn apply_patch;
  WorkspaceWriteFn write;
  WorkspaceRevertFn revert;
  WorkspaceMkdirFn mkdir;
  WorkspaceDeleteFn delete_;
  WorkspaceRenameFn rename;
  WorkspaceCopyFn copy;
  WorkspaceDiffFn diff;
  WorkspaceWatchStartFn watch_start;
  WorkspaceWatchStopFn watch_stop;
} WorkspaceOpsV1;

typedef struct ExecRunRequest {
  struct Str command;
  struct Str cwd;
  const struct KeyValue *env;
  uintptr_t env_len;
  struct OptU64 timeout_ms;
  struct Str workspace;
  struct ExecSandboxSpec sandbox;
} ExecRunRequest;

typedef struct ExecRunResponse {
  struct Str execution_id;
  bool finished;
  int32_t exit_code;
  struct Str stdout;
  struct Str stderr;
} ExecRunResponse;

typedef void (*ExecRunFn)(void *plugin,
                          const struct ExecRunRequest *request,
                          struct ExecRunResponse *out_response,
                          const struct CallInfoV1 *call,
                          struct Status *status);

typedef struct ExecCancelRequest {
  struct Str execution_id;
} ExecCancelRequest;

typedef void (*ExecCancelFn)(void *plugin,
                             const struct ExecCancelRequest *request,
                             const struct CallInfoV1 *call,
                             struct Status *status);

typedef struct ExecStatusRequest {
  struct Str execution_id;
} ExecStatusRequest;

typedef struct ExecStatusResponse {
  struct Str execution_id;
  bool finished;
  int32_t exit_code;
  struct Str stdout;
  struct Str stderr;
} ExecStatusResponse;

typedef void (*ExecStatusFn)(void *plugin,
                             const struct ExecStatusRequest *request,
                             struct ExecStatusResponse *out_response,
                             const struct CallInfoV1 *call,
                             struct Status *status);

typedef struct Bytes {
  const uint8_t *ptr;
  uintptr_t len;
} Bytes;

typedef struct ExecWriteStdinRequest {
  struct Str execution_id;
  struct Bytes data;
} ExecWriteStdinRequest;

typedef struct ExecWriteStdinResponse {
  uint64_t written;
} ExecWriteStdinResponse;

typedef void (*ExecWriteStdinFn)(void *plugin,
                                 const struct ExecWriteStdinRequest *request,
                                 struct ExecWriteStdinResponse *out_response,
                                 const struct CallInfoV1 *call,
                                 struct Status *status);

typedef struct ExecSignalRequest {
  struct Str execution_id;
  enum ExecSignal signal;
} ExecSignalRequest;

typedef struct ExecSignalResponse {
  bool signalled;
} ExecSignalResponse;

typedef void (*ExecSignalFn)(void *plugin,
                             const struct ExecSignalRequest *request,
                             struct ExecSignalResponse *out_response,
                             const struct CallInfoV1 *call,
                             struct Status *status);

typedef struct ExecResizePtyRequest {
  struct Str execution_id;
  uint32_t rows;
  uint32_t cols;
} ExecResizePtyRequest;

typedef struct ExecResizePtyResponse {
  bool resized;
} ExecResizePtyResponse;

typedef void (*ExecResizePtyFn)(void *plugin,
                                const struct ExecResizePtyRequest *request,
                                struct ExecResizePtyResponse *out_response,
                                const struct CallInfoV1 *call,
                                struct Status *status);

typedef struct ExecutorOpsV1 {
  uint32_t struct_size;
  uint32_t abi_major;
  uint32_t abi_minor;
  DescribeFn describe;
  CreateFn create;
  DestroyFn destroy;
  ExecRunFn run;
  ExecCancelFn cancel;
  ExecStatusFn status;
  ExecWriteStdinFn write_stdin;
  ExecSignalFn signal;
  ExecResizePtyFn resize_pty;
} ExecutorOpsV1;

typedef struct KgGetNodeRequest {
  struct Str namespace_;
  struct Str id;
} KgGetNodeRequest;

typedef struct KgGetNodeResponse {
  const struct KgNode *node;
} KgGetNodeResponse;

typedef void (*KgGetNodeFn)(void *plugin,
                            const struct KgGetNodeRequest *request,
                            struct KgGetNodeResponse *out_response,
                            const struct CallInfoV1 *call,
                            struct Status *status);

typedef struct KgUpsertNodesRequest {
  struct Str namespace_;
  const struct KgNode *nodes;
  uintptr_t nodes_len;
} KgUpsertNodesRequest;

typedef struct KgUpsertNodesResponse {
  uint64_t count;
} KgUpsertNodesResponse;

typedef void (*KgUpsertNodesFn)(void *plugin,
                                const struct KgUpsertNodesRequest *request,
                                struct KgUpsertNodesResponse *out_response,
                                const struct CallInfoV1 *call,
                                struct Status *status);

typedef struct KgUpsertEdgesRequest {
  struct Str namespace_;
  const struct KgEdge *edges;
  uintptr_t edges_len;
} KgUpsertEdgesRequest;

typedef struct KgUpsertEdgesResponse {
  uint64_t count;
} KgUpsertEdgesResponse;

typedef void (*KgUpsertEdgesFn)(void *plugin,
                                const struct KgUpsertEdgesRequest *request,
                                struct KgUpsertEdgesResponse *out_response,
                                const struct CallInfoV1 *call,
                                struct Status *status);

typedef struct KgDeleteRequest {
  struct Str namespace_;
  struct Str id;
} KgDeleteRequest;

typedef struct KgDeleteResponse {
  bool deleted;
} KgDeleteResponse;

typedef void (*KgDeleteFn)(void *plugin,
                           const struct KgDeleteRequest *request,
                           struct KgDeleteResponse *out_response,
                           const struct CallInfoV1 *call,
                           struct Status *status);

typedef struct KgQueryRequest {
  struct Str namespace_;
  struct Str query;
  struct OptU32 limit;
} KgQueryRequest;

typedef struct KgQueryResponse {
  const struct KgNode *nodes;
  uintptr_t nodes_len;
  const struct KgEdge *edges;
  uintptr_t edges_len;
} KgQueryResponse;

typedef void (*KgQueryFn)(void *plugin,
                          const struct KgQueryRequest *request,
                          struct KgQueryResponse *out_response,
                          const struct CallInfoV1 *call,
                          struct Status *status);

typedef struct KgNeighborsRequest {
  struct Str namespace_;
  struct Str id;
} KgNeighborsRequest;

typedef struct KgNeighborsResponse {
  const struct KgNode *nodes;
  uintptr_t nodes_len;
  const struct KgEdge *edges;
  uintptr_t edges_len;
} KgNeighborsResponse;

typedef void (*KgNeighborsFn)(void *plugin,
                              const struct KgNeighborsRequest *request,
                              struct KgNeighborsResponse *out_response,
                              const struct CallInfoV1 *call,
                              struct Status *status);

typedef struct KgTraverseRequest {
  struct Str namespace_;
  struct Str start;
  uint32_t depth;
} KgTraverseRequest;

typedef struct KgPath {
  const struct KgNode *nodes;
  uintptr_t nodes_len;
  const struct KgEdge *edges;
  uintptr_t edges_len;
} KgPath;

typedef struct KgTraverseResponse {
  const struct KgPath *paths;
  uintptr_t paths_len;
} KgTraverseResponse;

typedef void (*KgTraverseFn)(void *plugin,
                             const struct KgTraverseRequest *request,
                             struct KgTraverseResponse *out_response,
                             const struct CallInfoV1 *call,
                             struct Status *status);

typedef struct KgSchemaGetRequest {
  struct Str namespace_;
} KgSchemaGetRequest;

typedef struct KgSchema {
  struct Str name;
  struct Version version;
  const struct Str *node_kinds;
  uintptr_t node_kinds_len;
  const struct Str *edge_kinds;
  uintptr_t edge_kinds_len;
} KgSchema;

typedef struct KgSchemaGetResponse {
  struct KgSchema schema;
} KgSchemaGetResponse;

typedef void (*KgSchemaGetFn)(void *plugin,
                              const struct KgSchemaGetRequest *request,
                              struct KgSchemaGetResponse *out_response,
                              const struct CallInfoV1 *call,
                              struct Status *status);

typedef struct KgSchemaSetRequest {
  struct Str namespace_;
  struct KgSchema schema;
} KgSchemaSetRequest;

typedef struct KgSchemaSetResponse {
  bool saved;
} KgSchemaSetResponse;

typedef void (*KgSchemaSetFn)(void *plugin,
                              const struct KgSchemaSetRequest *request,
                              struct KgSchemaSetResponse *out_response,
                              const struct CallInfoV1 *call,
                              struct Status *status);

typedef struct KgBeginTxRequest {
  struct Str namespace_;
} KgBeginTxRequest;

typedef struct KgBeginTxResponse {
  struct Str transaction_id;
} KgBeginTxResponse;

typedef void (*KgBeginTxFn)(void *plugin,
                            const struct KgBeginTxRequest *request,
                            struct KgBeginTxResponse *out_response,
                            const struct CallInfoV1 *call,
                            struct Status *status);

typedef struct KgCommitTxRequest {
  struct Str transaction_id;
} KgCommitTxRequest;

typedef struct KgCommitTxResponse {
  bool committed;
} KgCommitTxResponse;

typedef void (*KgCommitTxFn)(void *plugin,
                             const struct KgCommitTxRequest *request,
                             struct KgCommitTxResponse *out_response,
                             const struct CallInfoV1 *call,
                             struct Status *status);

typedef struct KgRollbackTxRequest {
  struct Str transaction_id;
} KgRollbackTxRequest;

typedef struct KgRollbackTxResponse {
  bool rolled_back;
} KgRollbackTxResponse;

typedef void (*KgRollbackTxFn)(void *plugin,
                               const struct KgRollbackTxRequest *request,
                               struct KgRollbackTxResponse *out_response,
                               const struct CallInfoV1 *call,
                               struct Status *status);

typedef struct KgDeleteNamespaceRequest {
  struct Str namespace_;
} KgDeleteNamespaceRequest;

typedef struct KgDeleteNamespaceResponse {
  bool deleted;
} KgDeleteNamespaceResponse;

typedef void (*KgDeleteNamespaceFn)(void *plugin,
                                    const struct KgDeleteNamespaceRequest *request,
                                    struct KgDeleteNamespaceResponse *out_response,
                                    const struct CallInfoV1 *call,
                                    struct Status *status);

typedef struct KgExportRequest {
  struct Str namespace_;
} KgExportRequest;

typedef struct KgExportResponse {
  struct Bytes data;
} KgExportResponse;

typedef void (*KgExportFn)(void *plugin,
                           const struct KgExportRequest *request,
                           struct KgExportResponse *out_response,
                           const struct CallInfoV1 *call,
                           struct Status *status);

typedef struct KgImportRequest {
  struct Str namespace_;
  struct Bytes data;
} KgImportRequest;

typedef struct KgImportResponse {
  uint64_t nodes;
  uint64_t edges;
} KgImportResponse;

typedef void (*KgImportFn)(void *plugin,
                           const struct KgImportRequest *request,
                           struct KgImportResponse *out_response,
                           const struct CallInfoV1 *call,
                           struct Status *status);

typedef struct KnowledgeOpsV1 {
  uint32_t struct_size;
  uint32_t abi_major;
  uint32_t abi_minor;
  DescribeFn describe;
  CreateFn create;
  DestroyFn destroy;
  KgGetNodeFn get_node;
  KgUpsertNodesFn upsert_nodes;
  KgUpsertEdgesFn upsert_edges;
  KgDeleteFn delete_;
  KgQueryFn query;
  KgNeighborsFn neighbors;
  KgTraverseFn traverse;
  KgSchemaGetFn get_schema;
  KgSchemaSetFn set_schema;
  KgBeginTxFn begin_tx;
  KgCommitTxFn commit_tx;
  KgRollbackTxFn rollback_tx;
  KgDeleteNamespaceFn delete_namespace;
  KgExportFn export_;
  KgImportFn import;
} KnowledgeOpsV1;

typedef void (*SubagentSpawnFn)(void *plugin,
                                const struct SubagentSpawnRequest *request,
                                struct SubagentSpawnResponse *out_response,
                                const struct CallInfoV1 *call,
                                struct Status *status);

typedef struct SubagentSendRequest {
  struct Str id;
  struct Message message;
} SubagentSendRequest;

typedef struct SubagentSendResponse {
  bool accepted;
} SubagentSendResponse;

typedef void (*SubagentSendFn)(void *plugin,
                               const struct SubagentSendRequest *request,
                               struct SubagentSendResponse *out_response,
                               const struct CallInfoV1 *call,
                               struct Status *status);

typedef struct SubagentWaitRequest {
  struct Str id;
  struct OptU64 timeout_ms;
} SubagentWaitRequest;

typedef struct SubagentResult {
  struct Str id;
  enum SubagentStatus status;
  struct Message message;
} SubagentResult;

typedef struct SubagentWaitResponse {
  struct Str id;
  bool done;
  struct SubagentResult result;
} SubagentWaitResponse;

typedef void (*SubagentWaitFn)(void *plugin,
                               const struct SubagentWaitRequest *request,
                               struct SubagentWaitResponse *out_response,
                               const struct CallInfoV1 *call,
                               struct Status *status);

typedef struct SubagentCancelRequest {
  struct Str id;
} SubagentCancelRequest;

typedef struct SubagentCancelResponse {
  bool cancelled;
} SubagentCancelResponse;

typedef void (*SubagentCancelFn)(void *plugin,
                                 const struct SubagentCancelRequest *request,
                                 struct SubagentCancelResponse *out_response,
                                 const struct CallInfoV1 *call,
                                 struct Status *status);

typedef struct SubagentListResponse {
  const struct SubagentHandle *agents;
  uintptr_t agents_len;
} SubagentListResponse;

typedef void (*SubagentListFn)(void *plugin,
                               struct SubagentListResponse *out_response,
                               const struct CallInfoV1 *call,
                               struct Status *status);

typedef struct SubagentStatusRequest {
  struct Str id;
} SubagentStatusRequest;

typedef struct SubagentStatusResponse {
  struct Str id;
  enum SubagentStatus status;
} SubagentStatusResponse;

typedef void (*SubagentStatusFn)(void *plugin,
                                 const struct SubagentStatusRequest *request,
                                 struct SubagentStatusResponse *out_response,
                                 const struct CallInfoV1 *call,
                                 struct Status *status);

typedef struct SubagentOpsV1 {
  uint32_t struct_size;
  uint32_t abi_major;
  uint32_t abi_minor;
  DescribeFn describe;
  CreateFn create;
  DestroyFn destroy;
  SubagentSpawnFn spawn;
  SubagentSendFn send;
  SubagentWaitFn wait;
  SubagentCancelFn cancel;
  SubagentListFn list;
  SubagentStatusFn status;
} SubagentOpsV1;

typedef struct SessionCreateRequest {
  struct Str title;
} SessionCreateRequest;

typedef struct SessionInfo {
  struct SessionId id;
  uint64_t created_at_unix_ms;
  uint64_t updated_at_unix_ms;
  struct Str title;
} SessionInfo;

typedef struct SessionCreateResponse {
  struct SessionInfo session;
} SessionCreateResponse;

typedef void (*SessionCreateFn)(void *plugin,
                                const struct SessionCreateRequest *request,
                                struct SessionCreateResponse *out_response,
                                const struct CallInfoV1 *call,
                                struct Status *status);

typedef struct SessionLoadRequest {
  struct SessionId id;
} SessionLoadRequest;

typedef struct SessionLoadResponse {
  struct SessionInfo session;
} SessionLoadResponse;

typedef void (*SessionLoadFn)(void *plugin,
                              const struct SessionLoadRequest *request,
                              struct SessionLoadResponse *out_response,
                              const struct CallInfoV1 *call,
                              struct Status *status);

typedef struct SessionSaveRequest {
  struct SessionInfo session;
} SessionSaveRequest;

typedef struct SessionSaveResponse {
  bool saved;
} SessionSaveResponse;

typedef void (*SessionSaveFn)(void *plugin,
                              const struct SessionSaveRequest *request,
                              struct SessionSaveResponse *out_response,
                              const struct CallInfoV1 *call,
                              struct Status *status);

typedef struct SessionListResponse {
  const struct SessionInfo *sessions;
  uintptr_t sessions_len;
} SessionListResponse;

typedef void (*SessionListFn)(void *plugin,
                              struct SessionListResponse *out_response,
                              const struct CallInfoV1 *call,
                              struct Status *status);

typedef struct SessionResumeRequest {
  struct SessionId id;
} SessionResumeRequest;

typedef struct SessionResumeResponse {
  struct SessionInfo session;
} SessionResumeResponse;

typedef void (*SessionResumeFn)(void *plugin,
                                const struct SessionResumeRequest *request,
                                struct SessionResumeResponse *out_response,
                                const struct CallInfoV1 *call,
                                struct Status *status);

typedef struct SessionCloseRequest {
  struct SessionId id;
} SessionCloseRequest;

typedef struct SessionCloseResponse {
  bool closed;
} SessionCloseResponse;

typedef void (*SessionCloseFn)(void *plugin,
                               const struct SessionCloseRequest *request,
                               struct SessionCloseResponse *out_response,
                               const struct CallInfoV1 *call,
                               struct Status *status);

typedef struct SessionOpsV1 {
  uint32_t struct_size;
  uint32_t abi_major;
  uint32_t abi_minor;
  DescribeFn describe;
  CreateFn create;
  DestroyFn destroy;
  SessionCreateFn create_session;
  SessionLoadFn load;
  SessionSaveFn save;
  SessionListFn list;
  SessionResumeFn resume;
  SessionCloseFn close;
} SessionOpsV1;

typedef struct TurnStartRequest {
  struct SessionId session_id;
} TurnStartRequest;

typedef struct TurnStartResponse {
  struct TurnId turn_id;
} TurnStartResponse;

typedef void (*TurnStartFn)(void *plugin,
                            const struct TurnStartRequest *request,
                            struct TurnStartResponse *out_response,
                            const struct CallInfoV1 *call,
                            struct Status *status);

typedef struct TurnCancelRequest {
  struct TurnId turn_id;
} TurnCancelRequest;

typedef struct TurnCancelResponse {
  bool cancelled;
} TurnCancelResponse;

typedef void (*TurnCancelFn)(void *plugin,
                             const struct TurnCancelRequest *request,
                             struct TurnCancelResponse *out_response,
                             const struct CallInfoV1 *call,
                             struct Status *status);

typedef struct TurnStatusRequest {
  struct TurnId turn_id;
} TurnStatusRequest;

typedef struct TurnStatusResponse {
  struct TurnId turn_id;
  enum TurnStatus status;
} TurnStatusResponse;

typedef void (*TurnStatusFn)(void *plugin,
                             const struct TurnStatusRequest *request,
                             struct TurnStatusResponse *out_response,
                             const struct CallInfoV1 *call,
                             struct Status *status);

typedef struct TurnEventsRequest {
  struct TurnId turn_id;
} TurnEventsRequest;

typedef struct TurnEventsResponse {
  const struct EventEnvelope *events;
  uintptr_t events_len;
} TurnEventsResponse;

typedef void (*TurnEventsFn)(void *plugin,
                             const struct TurnEventsRequest *request,
                             struct TurnEventsResponse *out_response,
                             const struct CallInfoV1 *call,
                             struct Status *status);

typedef struct TurnOpsV1 {
  uint32_t struct_size;
  uint32_t abi_major;
  uint32_t abi_minor;
  DescribeFn describe;
  CreateFn create;
  DestroyFn destroy;
  TurnStartFn start_turn;
  TurnCancelFn cancel_turn;
  TurnStatusFn get_turn_status;
  TurnEventsFn get_turn_events;
} TurnOpsV1;

typedef void (*StreamEmitFn)(void *host_context,
                             struct CallId call_id,
                             uint64_t seq,
                             const struct Value *payload,
                             struct Status *status);

typedef void (*StreamDoneFn)(void *host_context, struct CallId call_id);

typedef struct StreamSinkV1 {
  void *host_context;
  StreamEmitFn emit;
  StreamDoneFn done;
} StreamSinkV1;

#ifdef __cplusplus
extern "C" {
#endif // __cplusplus

extern const struct PluginOpsV1 *plugin_ops_v1(void);

extern const struct ModelOpsV1 *plugin_model_ops_v1(void);

extern const struct EmbeddingOpsV1 *plugin_embedding_ops_v1(void);

extern const struct ToolOpsV1 *plugin_tool_ops_v1(void);

extern const struct MemoryOpsV1 *plugin_memory_ops_v1(void);

extern const struct ContextOpsV1 *plugin_context_ops_v1(void);

extern const struct ChannelOpsV1 *plugin_channel_ops_v1(void);

extern const struct PolicyOpsV1 *plugin_policy_ops_v1(void);

extern const struct StrategyOpsV1 *plugin_strategy_ops_v1(void);

extern const struct ObserverOpsV1 *plugin_observer_ops_v1(void);

extern const struct WorkspaceOpsV1 *plugin_workspace_ops_v1(void);

extern const struct ExecutorOpsV1 *plugin_executor_ops_v1(void);

extern const struct KnowledgeOpsV1 *plugin_knowledge_ops_v1(void);

extern const struct SubagentOpsV1 *plugin_subagent_ops_v1(void);

extern const struct SessionOpsV1 *plugin_session_ops_v1(void);

extern const struct TurnOpsV1 *plugin_turn_ops_v1(void);

#ifdef __cplusplus
}  // extern "C"
#endif  // __cplusplus

#endif  /* AGENT_ABI_H */

use crate::{KeyValue, OptF32, OptI64, OptU32, OptU64, Str, ToolCallId, Value};

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    System = 0,
    User = 1,
    Assistant = 2,
    Tool = 3,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopReason {
    EndTurn = 0,
    ToolUse = 1,
    MaxTokens = 2,
    StopSequence = 3,
    ContentFilter = 4,
    Unknown = 5,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageSourceTag {
    Url = 0,
    Base64 = 1,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ImageSourceUrl {
    pub url: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ImageSourceBase64 {
    pub media_type: Str,
    pub data: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub union ImageSourceData {
    pub url: ImageSourceUrl,
    pub base64: ImageSourceBase64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ImageSource {
    pub tag: ImageSourceTag,
    pub data: ImageSourceData,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContentPartTag {
    Text = 0,
    Image = 1,
    Json = 2,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ContentPartText {
    pub text: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ContentPartImage {
    pub source: ImageSource,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ContentPartJson {
    pub value: Value,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub union ContentPartData {
    pub text: ContentPartText,
    pub image: ContentPartImage,
    pub json: ContentPartJson,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ContentPart {
    pub tag: ContentPartTag,
    pub data: ContentPartData,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ToolDefinition {
    pub name: Str,
    pub description: Str,
    pub input_schema: Value,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ToolCall {
    pub id: ToolCallId,
    pub name: Str,
    pub arguments: Value,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Message {
    pub role: Role,
    pub content: *const ContentPart,
    pub content_len: usize,
    pub tool_calls: *const ToolCall,
    pub tool_calls_len: usize,
    pub tool_call_id: ToolCallId,
    pub name: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct GenerationParams {
    pub temperature: OptF32,
    pub top_p: OptF32,
    pub max_output_tokens: OptU32,
    pub stop_sequences: *const Str,
    pub stop_sequences_len: usize,
    pub seed: OptI64,
    pub extra: *const KeyValue,
    pub extra_len: usize,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Usage {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_input_tokens: OptU64,
    pub cache_creation_input_tokens: OptU64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ModelInfo {
    pub id: Str,
    pub display_name: Str,
    pub context_window: OptU32,
    pub max_output_tokens: OptU32,
    pub supports_tools: bool,
    pub supports_images: bool,
    pub supports_reasoning: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ListModelsResponse {
    pub models: *const ModelInfo,
    pub models_len: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ModelRequest {
    pub model: Str,
    pub messages: *const Message,
    pub messages_len: usize,
    pub tools: *const ToolDefinition,
    pub tools_len: usize,
    pub params: GenerationParams,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ModelResponse {
    pub message: Message,
    pub stop_reason: StopReason,
    pub usage: *const Usage,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelStreamEventTag {
    TextDelta = 0,
    ReasoningDelta = 1,
    ToolCallDelta = 2,
    Usage = 3,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ModelStreamEventTextDelta {
    pub text: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ModelStreamEventReasoningDelta {
    pub text: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ModelStreamEventToolCallDelta {
    pub index: u32,
    pub id: ToolCallId,
    pub name: Str,
    pub arguments_delta: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ModelStreamEventUsage {
    pub usage: Usage,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub union ModelStreamEventData {
    pub text_delta: ModelStreamEventTextDelta,
    pub reasoning_delta: ModelStreamEventReasoningDelta,
    pub tool_call_delta: ModelStreamEventToolCallDelta,
    pub usage: ModelStreamEventUsage,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ModelStreamEvent {
    pub tag: ModelStreamEventTag,
    pub data: ModelStreamEventData,
}

use crate::{ContentPart, Str, ToolCallId, Value};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ToolAnnotations {
    pub read_only: bool,
    pub destructive: bool,
    pub idempotent: bool,
    pub open_world: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ToolDescriptor {
    pub name: Str,
    pub description: Str,
    pub input_schema: Value,
    pub output_schema: *const Value,
    pub annotations: *const ToolAnnotations,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ListToolsResponse {
    pub tools: *const ToolDescriptor,
    pub tools_len: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ExecuteToolRequest {
    pub tool_call_id: ToolCallId,
    pub tool: Str,
    pub arguments: Value,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ToolExecutionResult {
    pub content: *const ContentPart,
    pub content_len: usize,
    pub is_error: bool,
    pub structured: *const Value,
}

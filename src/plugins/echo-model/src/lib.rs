use abi::{
    CallInfoV1, ContentPart, ContentPartData, ContentPartTag, ContentPartText, HostOpsV1,
    ListModelsResponse, Message, ModelDriver, ModelInfo, ModelRequest, ModelResponse, OptU32, Role,
    Status, StopReason, Str, ToolCallId, Value,
};

const fn text(bytes: &'static [u8]) -> Str {
    Str {
        ptr: bytes.as_ptr(),
        len: bytes.len(),
    }
}

const EMPTY: Str = Str {
    ptr: std::ptr::null(),
    len: 0,
};

struct Shared<T>(T);
unsafe impl<T> Sync for Shared<T> {}

static RESPONSE_CONTENT: Shared<[ContentPart; 1]> = Shared([ContentPart {
    tag: ContentPartTag::Text,
    data: ContentPartData {
        text: ContentPartText {
            text: text(b"hello from echo model"),
        },
    },
}]);

static RESPONSE: Shared<ModelResponse> = Shared(ModelResponse {
    message: Message {
        role: Role::Assistant,
        content: RESPONSE_CONTENT.0.as_ptr(),
        content_len: 1,
        tool_calls: std::ptr::null(),
        tool_calls_len: 0,
        tool_call_id: ToolCallId { value: EMPTY },
        name: EMPTY,
    },
    stop_reason: StopReason::EndTurn,
    usage: std::ptr::null(),
});

static MODELS: Shared<[ModelInfo; 1]> = Shared([ModelInfo {
    id: text(b"echo"),
    display_name: text(b"Echo Model"),
    context_window: OptU32 {
        present: false,
        value: 0,
    },
    max_output_tokens: OptU32 {
        present: false,
        value: 0,
    },
    supports_tools: false,
    supports_images: false,
    supports_reasoning: false,
}]);

#[abi::plugin(
    name = "local.echo-model",
    version = "0.1.0",
    description = "Example echo model plugin",
    aspects = [model]
)]
pub struct EchoModel;

impl EchoModel {
    pub fn init(_host: &HostOpsV1, _config: &Value) -> Result<Self, Status> {
        Ok(Self)
    }

    pub fn finalize(self) {}
}

#[abi::driver]
impl ModelDriver for EchoModel {
    fn generate(
        &mut self,
        _request: &ModelRequest,
        _call: &CallInfoV1,
    ) -> Result<ModelResponse, Status> {
        Ok(RESPONSE.0)
    }

    fn list_models(&self, _call: &CallInfoV1) -> Result<ListModelsResponse, Status> {
        Ok(ListModelsResponse {
            models: MODELS.0.as_ptr(),
            models_len: 1,
        })
    }
}

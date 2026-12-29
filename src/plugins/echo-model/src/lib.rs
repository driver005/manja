use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};

use abi::{
    CallInfoV1, ContentPart, ContentPartData, ContentPartTag, ContentPartText, ContractDescriptor,
    ContractId, HostOpsV1, ListModelsResponse, Message, ModelDriver, ModelInfo, ModelOpsV1,
    ModelRequest, ModelResponse, OptU32, Plugin, PluginDescriptor, PluginId, Role, Status,
    StatusCode, StopReason, Str, ToolCallId, Value, Version,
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

const VERSION: Version = Version {
    major: 0,
    minor: 1,
    patch: 0,
    pre: EMPTY,
    build: EMPTY,
};

fn set_status(status: *mut Status, code: StatusCode) {
    if let Some(status) = unsafe { status.as_mut() } {
        status.code = code;
    }
}

struct Shared<T>(T);
unsafe impl<T> Sync for Shared<T> {}

static METHODS: Shared<[Str; 2]> = Shared([text(b"generate"), text(b"list_models")]);

static CONTRACTS: Shared<[ContractDescriptor; 1]> = Shared([ContractDescriptor {
    id: ContractId {
        value: text(b"agent.model.v1"),
    },
    methods: METHODS.0.as_ptr(),
    methods_len: 2,
}]);

static DESCRIPTOR: Shared<PluginDescriptor> = Shared(PluginDescriptor {
    schema: text(b"agent.plugin.v1"),
    id: PluginId {
        value: text(b"local.echo-model"),
    },
    version: VERSION,
    display_name: text(b"Echo Model"),
    description: text(b"Example model plugin implemented with abi traits"),
    contracts: CONTRACTS.0.as_ptr(),
    contracts_len: 1,
    config_schema: std::ptr::null(),
});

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

struct EchoModel;

impl Plugin for EchoModel {
    fn describe() -> PluginDescriptor {
        DESCRIPTOR.0
    }

    fn create(_host: &HostOpsV1, _config: &Value) -> Result<Self, Status> {
        Ok(Self)
    }

    fn destroy(self: Box<Self>) {}
}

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

unsafe extern "C" fn describe(
    _host: *const HostOpsV1,
    out_descriptor: *mut PluginDescriptor,
    status: *mut Status,
) {
    if status.is_null() {
        return;
    }
    if out_descriptor.is_null() {
        set_status(status, StatusCode::InvalidArgument);
        return;
    }
    let result = catch_unwind(AssertUnwindSafe(|| <EchoModel as Plugin>::describe()));
    match result {
        Ok(descriptor) => {
            unsafe { *out_descriptor = descriptor };
            set_status(status, StatusCode::Ok);
        }
        Err(_) => set_status(status, StatusCode::Panic),
    }
}

unsafe extern "C" fn create(
    host: *const HostOpsV1,
    config: *const Value,
    out_plugin: *mut *mut c_void,
    status: *mut Status,
) {
    if status.is_null() {
        return;
    }
    if out_plugin.is_null() || host.is_null() || config.is_null() {
        set_status(status, StatusCode::InvalidArgument);
        return;
    }
    let result = catch_unwind(AssertUnwindSafe(|| unsafe {
        <EchoModel as Plugin>::create(&*host, &*config)
    }));
    match result {
        Ok(Ok(plugin)) => {
            unsafe { *out_plugin = Box::into_raw(Box::new(plugin)).cast::<c_void>() };
            set_status(status, StatusCode::Ok);
        }
        Ok(Err(error)) => unsafe { *status = error },
        Err(_) => set_status(status, StatusCode::Panic),
    }
}

unsafe extern "C" fn destroy(plugin: *mut c_void) {
    if !plugin.is_null() {
        let _ = catch_unwind(AssertUnwindSafe(|| unsafe {
            <EchoModel as Plugin>::destroy(Box::from_raw(plugin.cast::<EchoModel>()))
        }));
    }
}

unsafe extern "C" fn generate(
    plugin: *mut c_void,
    request: *const ModelRequest,
    out_response: *mut ModelResponse,
    call: *const CallInfoV1,
    status: *mut Status,
) {
    if status.is_null() {
        return;
    }
    if plugin.is_null() || request.is_null() || out_response.is_null() || call.is_null() {
        set_status(status, StatusCode::InvalidArgument);
        return;
    }
    let result = catch_unwind(AssertUnwindSafe(|| unsafe {
        <EchoModel as ModelDriver>::generate(&mut *plugin.cast::<EchoModel>(), &*request, &*call)
    }));
    match result {
        Ok(Ok(response)) => {
            unsafe { *out_response = response };
            set_status(status, StatusCode::Ok);
        }
        Ok(Err(error)) => unsafe { *status = error },
        Err(_) => set_status(status, StatusCode::Panic),
    }
}

unsafe extern "C" fn list_models(
    plugin: *mut c_void,
    out_response: *mut ListModelsResponse,
    call: *const CallInfoV1,
    status: *mut Status,
) {
    if status.is_null() {
        return;
    }
    if plugin.is_null() || out_response.is_null() || call.is_null() {
        set_status(status, StatusCode::InvalidArgument);
        return;
    }
    let result = catch_unwind(AssertUnwindSafe(|| unsafe {
        <EchoModel as ModelDriver>::list_models(&*plugin.cast::<EchoModel>(), &*call)
    }));
    match result {
        Ok(Ok(response)) => {
            unsafe { *out_response = response };
            set_status(status, StatusCode::Ok);
        }
        Ok(Err(error)) => unsafe { *status = error },
        Err(_) => set_status(status, StatusCode::Panic),
    }
}

static OPS: ModelOpsV1 = ModelOpsV1 {
    struct_size: std::mem::size_of::<ModelOpsV1>() as u32,
    abi_major: 1,
    abi_minor: 0,
    describe: Some(describe),
    create: Some(create),
    destroy: Some(destroy),
    generate: Some(generate),
    list_models: Some(list_models),
};

#[unsafe(no_mangle)]
pub extern "C" fn plugin_model_ops_v1() -> *const ModelOpsV1 {
    &OPS
}

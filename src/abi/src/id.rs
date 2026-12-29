use crate::Str;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct CallId {
    pub value: Str,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct SessionId {
    pub value: Str,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct TurnId {
    pub value: Str,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ToolCallId {
    pub value: Str,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct PluginId {
    pub value: Str,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ContractId {
    pub value: Str,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct EventTopic {
    pub value: Str,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ErrorCode {
    pub value: Str,
}

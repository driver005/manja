use crate::{KeyValue, OptU64, Str};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ExecSandboxSpec {
    pub filesystem: Str,
    pub network: Str,
    pub writable: Str,
    pub max_memory_bytes: OptU64,
    pub max_cpu_ms: OptU64,
    pub max_output_bytes: OptU64,
    pub allow_process_spawn: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ExecRunRequest {
    pub command: Str,
    pub cwd: Str,
    pub env: *const KeyValue,
    pub env_len: usize,
    pub timeout_ms: OptU64,
    pub workspace: Str,
    pub sandbox: ExecSandboxSpec,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ExecRunResponse {
    pub execution_id: Str,
    pub finished: bool,
    pub exit_code: i32,
    pub stdout: Str,
    pub stderr: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ExecCancelRequest {
    pub execution_id: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ExecStatusRequest {
    pub execution_id: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ExecStatusResponse {
    pub execution_id: Str,
    pub finished: bool,
    pub exit_code: i32,
    pub stdout: Str,
    pub stderr: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ExecWriteStdinRequest {
    pub execution_id: Str,
    pub data: crate::Bytes,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ExecWriteStdinResponse {
    pub written: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExecSignal {
    Interrupt = 0,
    Terminate = 1,
    Kill = 2,
    Hangup = 3,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ExecSignalRequest {
    pub execution_id: Str,
    pub signal: ExecSignal,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ExecSignalResponse {
    pub signalled: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ExecResizePtyRequest {
    pub execution_id: Str,
    pub rows: u32,
    pub cols: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ExecResizePtyResponse {
    pub resized: bool,
}

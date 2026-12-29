use std::ffi::c_void;

use crate::{
    ApprovalRequest, ApprovalResponse, CallId, CallRequest, CallResponse, EventEnvelope,
    LeaseAcquireRequest, LeaseAcquireResponse, LogRequest, Status, StatusCode, Str,
    SubagentSpawnRequest, SubagentSpawnResponse, Value,
};

pub type AllocFn = Option<
    unsafe extern "C" fn(host_context: *mut c_void, size: usize, align: usize) -> *mut c_void,
>;

pub type FreeFn = Option<
    unsafe extern "C" fn(host_context: *mut c_void, ptr: *mut c_void, size: usize, align: usize),
>;

pub type SetStatusFn =
    Option<unsafe extern "C" fn(status: *mut Status, code: StatusCode, message: Str)>;

pub type InvokeFn = Option<
    unsafe extern "C" fn(
        host_context: *mut c_void,
        request: *const CallRequest,
        out_response: *mut CallResponse,
        status: *mut Status,
    ),
>;

pub type PublishFn = Option<
    unsafe extern "C" fn(
        host_context: *mut c_void,
        event: *const EventEnvelope,
        status: *mut Status,
    ),
>;

pub type LeaseAcquireFn = Option<
    unsafe extern "C" fn(
        host_context: *mut c_void,
        request: *const LeaseAcquireRequest,
        out_response: *mut LeaseAcquireResponse,
        status: *mut Status,
    ),
>;

pub type SessionSpawnFn = Option<
    unsafe extern "C" fn(
        host_context: *mut c_void,
        request: *const SubagentSpawnRequest,
        out_response: *mut SubagentSpawnResponse,
        status: *mut Status,
    ),
>;

pub type CancelRequestedFn =
    Option<unsafe extern "C" fn(host_context: *mut c_void, call_id: CallId) -> bool>;

pub type RequestApprovalFn = Option<
    unsafe extern "C" fn(
        host_context: *mut c_void,
        request: *const ApprovalRequest,
        out_response: *mut ApprovalResponse,
        status: *mut Status,
    ),
>;

pub type GetConfigFn = Option<
    unsafe extern "C" fn(
        host_context: *mut c_void,
        key: Str,
        out_value: *mut Value,
        status: *mut Status,
    ),
>;

pub type NowUnixMsFn = Option<unsafe extern "C" fn(host_context: *mut c_void) -> u64>;

pub type LogFn = Option<
    unsafe extern "C" fn(
        host_context: *mut c_void,
        request: *const LogRequest,
        status: *mut Status,
    ),
>;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct HostOpsV1 {
    pub struct_size: u32,
    pub abi_major: u32,
    pub abi_minor: u32,
    pub host_context: *mut c_void,
    pub alloc: AllocFn,
    pub free: FreeFn,
    pub set_status: SetStatusFn,
    pub invoke: InvokeFn,
    pub publish: PublishFn,
    pub lease_acquire: LeaseAcquireFn,
    pub session_spawn: SessionSpawnFn,
    pub cancel_requested: CancelRequestedFn,
    pub request_approval: RequestApprovalFn,
    pub get_config: GetConfigFn,
    pub now_unix_ms: NowUnixMsFn,
    pub log: LogFn,
}

use std::ffi::c_void;
use std::mem::MaybeUninit;

use crate::{CallInfoV1, CreateFn, DestroyFn, HostOpsV1, Status, StatusCode, Str, Value};

const EMPTY: Str = Str {
    ptr: std::ptr::null(),
    len: 0,
};

pub(crate) const fn ok_status() -> Status {
    Status {
        code: StatusCode::Ok,
        message: EMPTY,
        retryable: false,
        details: std::ptr::null(),
    }
}

pub(crate) const fn error_status(code: StatusCode) -> Status {
    Status {
        code,
        message: EMPTY,
        retryable: false,
        details: std::ptr::null(),
    }
}

/// Minimum bytes every ops table must expose: `struct_size`, `abi_major`,
/// `abi_minor`. Anything beyond is read only when `struct_size` covers it.
const OPS_HEADER_SIZE: u32 = 12;

/// Prefix-compatible table check: accept older, smaller tables.
pub(crate) fn validate_header(struct_size: u32, abi_major: u32) -> Result<(), Status> {
    if struct_size < OPS_HEADER_SIZE || abi_major != 1 {
        return Err(error_status(StatusCode::Unsupported));
    }
    Ok(())
}

/// Read one function pointer from an ops table if it lies within
/// `struct_size`. Returns `None` when the field is past the end of the
/// table (older plugin) — callers map that to `Unsupported`.
pub(crate) unsafe fn op_at<F: Copy>(base: *const u8, struct_size: u32, offset: usize) -> Option<F> {
    if offset + std::mem::size_of::<F>() > struct_size as usize {
        return None;
    }
    Some(unsafe { std::ptr::read_unaligned(base.add(offset) as *const F) })
}

fn finish<T>(out: MaybeUninit<T>, status: Status) -> Result<T, Status> {
    if status.code == StatusCode::Ok {
        Ok(unsafe { out.assume_init() })
    } else {
        Err(status)
    }
}

pub(crate) unsafe fn create(
    f: CreateFn,
    host: &HostOpsV1,
    config: &Value,
) -> Result<*mut c_void, Status> {
    let Some(f) = f else {
        return Err(error_status(StatusCode::Unsupported));
    };
    let mut instance: *mut c_void = std::ptr::null_mut();
    let mut status = ok_status();
    unsafe { f(host, config, &mut instance, &mut status) };
    if status.code != StatusCode::Ok {
        return Err(status);
    }
    if instance.is_null() {
        return Err(error_status(StatusCode::Internal));
    }
    Ok(instance)
}

pub(crate) unsafe fn destroy(f: DestroyFn, instance: *mut c_void) {
    if let Some(f) = f {
        if !instance.is_null() {
            unsafe { f(instance) };
        }
    }
}

pub(crate) unsafe fn call_in_out<Req, Res>(
    f: Option<
        unsafe extern "C" fn(*mut c_void, *const Req, *mut Res, *const CallInfoV1, *mut Status),
    >,
    instance: *mut c_void,
    request: &Req,
    call: &CallInfoV1,
) -> Result<Res, Status> {
    let Some(f) = f else {
        return Err(error_status(StatusCode::Unsupported));
    };
    let mut out = MaybeUninit::<Res>::zeroed();
    let mut status = ok_status();
    unsafe { f(instance, request, out.as_mut_ptr(), call, &mut status) };
    finish(out, status)
}

pub(crate) unsafe fn call_out<Res>(
    f: Option<unsafe extern "C" fn(*mut c_void, *mut Res, *const CallInfoV1, *mut Status)>,
    instance: *mut c_void,
    call: &CallInfoV1,
) -> Result<Res, Status> {
    let Some(f) = f else {
        return Err(error_status(StatusCode::Unsupported));
    };
    let mut out = MaybeUninit::<Res>::zeroed();
    let mut status = ok_status();
    unsafe { f(instance, out.as_mut_ptr(), call, &mut status) };
    finish(out, status)
}

pub(crate) unsafe fn call_in_unit<Req>(
    f: Option<unsafe extern "C" fn(*mut c_void, *const Req, *const CallInfoV1, *mut Status)>,
    instance: *mut c_void,
    request: &Req,
    call: &CallInfoV1,
) -> Result<(), Status> {
    let Some(f) = f else {
        return Err(error_status(StatusCode::Unsupported));
    };
    let mut status = ok_status();
    unsafe { f(instance, request, call, &mut status) };
    if status.code == StatusCode::Ok {
        Ok(())
    } else {
        Err(status)
    }
}

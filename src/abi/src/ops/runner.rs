use std::ffi::c_void;
use std::mem::MaybeUninit;

use crate::{
    CallInfoV1, CreateFn, DescribeFn, DestroyFn, HostOpsV1, PluginDescriptor, Status, StatusCode,
    Str, Value,
};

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

pub(crate) fn validate(struct_size: u32, abi_major: u32, expected_size: u32) -> Result<(), Status> {
    if struct_size < expected_size || abi_major != 1 {
        return Err(error_status(StatusCode::Unsupported));
    }
    Ok(())
}

fn finish<T>(out: MaybeUninit<T>, status: Status) -> Result<T, Status> {
    if status.code == StatusCode::Ok {
        Ok(unsafe { out.assume_init() })
    } else {
        Err(status)
    }
}

pub(crate) unsafe fn describe(f: DescribeFn, host: &HostOpsV1) -> Result<PluginDescriptor, Status> {
    let Some(f) = f else {
        return Err(error_status(StatusCode::Unsupported));
    };
    let mut out = MaybeUninit::<PluginDescriptor>::zeroed();
    let mut status = ok_status();
    unsafe { f(host, out.as_mut_ptr(), &mut status) };
    finish(out, status)
}

pub(crate) unsafe fn create(
    f: CreateFn,
    host: &HostOpsV1,
    config: &Value,
) -> Result<*mut c_void, Status> {
    let Some(f) = f else {
        return Err(error_status(StatusCode::Unsupported));
    };
    let mut plugin: *mut c_void = std::ptr::null_mut();
    let mut status = ok_status();
    unsafe { f(host, config, &mut plugin, &mut status) };
    if status.code != StatusCode::Ok {
        return Err(status);
    }
    if plugin.is_null() {
        return Err(error_status(StatusCode::Internal));
    }
    Ok(plugin)
}

pub(crate) unsafe fn destroy(f: DestroyFn, plugin: *mut c_void) {
    if let Some(f) = f {
        if !plugin.is_null() {
            unsafe { f(plugin) };
        }
    }
}

pub(crate) unsafe fn call_in_out<Req, Res>(
    f: Option<
        unsafe extern "C" fn(*mut c_void, *const Req, *mut Res, *const CallInfoV1, *mut Status),
    >,
    plugin: *mut c_void,
    request: &Req,
    call: &CallInfoV1,
) -> Result<Res, Status> {
    let Some(f) = f else {
        return Err(error_status(StatusCode::Unsupported));
    };
    let mut out = MaybeUninit::<Res>::zeroed();
    let mut status = ok_status();
    unsafe { f(plugin, request, out.as_mut_ptr(), call, &mut status) };
    finish(out, status)
}

pub(crate) unsafe fn call_out<Res>(
    f: Option<unsafe extern "C" fn(*mut c_void, *mut Res, *const CallInfoV1, *mut Status)>,
    plugin: *mut c_void,
    call: &CallInfoV1,
) -> Result<Res, Status> {
    let Some(f) = f else {
        return Err(error_status(StatusCode::Unsupported));
    };
    let mut out = MaybeUninit::<Res>::zeroed();
    let mut status = ok_status();
    unsafe { f(plugin, out.as_mut_ptr(), call, &mut status) };
    finish(out, status)
}

pub(crate) unsafe fn call_in_unit<Req>(
    f: Option<unsafe extern "C" fn(*mut c_void, *const Req, *const CallInfoV1, *mut Status)>,
    plugin: *mut c_void,
    request: &Req,
    call: &CallInfoV1,
) -> Result<(), Status> {
    let Some(f) = f else {
        return Err(error_status(StatusCode::Unsupported));
    };
    let mut status = ok_status();
    unsafe { f(plugin, request, call, &mut status) };
    if status.code == StatusCode::Ok {
        Ok(())
    } else {
        Err(status)
    }
}

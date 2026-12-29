use crate::Str;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusCode {
    Ok = 0,
    InvalidArgument = 1,
    NotFound = 2,
    PermissionDenied = 3,
    Cancelled = 4,
    DeadlineExceeded = 5,
    Unavailable = 6,
    Unsupported = 7,
    Internal = 8,
    Panic = 9,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Status {
    pub code: StatusCode,
    pub message: Str,
    pub retryable: bool,
    pub details: *const crate::Value,
}

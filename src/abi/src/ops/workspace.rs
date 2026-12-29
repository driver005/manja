use std::ffi::c_void;

use crate::{
    CallInfoV1, Status, WorkspaceApplyPatchRequest, WorkspaceApplyPatchResponse,
    WorkspaceCopyRequest, WorkspaceCopyResponse, WorkspaceDeleteRequest, WorkspaceDeleteResponse,
    WorkspaceDiffRequest, WorkspaceDiffResponse, WorkspaceListRequest, WorkspaceListResponse,
    WorkspaceMkdirRequest, WorkspaceMkdirResponse, WorkspaceReadRequest, WorkspaceReadResponse,
    WorkspaceRenameRequest, WorkspaceRenameResponse, WorkspaceRevertRequest,
    WorkspaceRevertResponse, WorkspaceSearchRequest, WorkspaceSearchResponse, WorkspaceStatRequest,
    WorkspaceStatResponse, WorkspaceWatchStartRequest, WorkspaceWatchStartResponse,
    WorkspaceWatchStopRequest, WorkspaceWatchStopResponse, WorkspaceWriteRequest,
    WorkspaceWriteResponse,
};

pub type WorkspaceStatFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const WorkspaceStatRequest,
        out_response: *mut WorkspaceStatResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type WorkspaceReadFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const WorkspaceReadRequest,
        out_response: *mut WorkspaceReadResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type WorkspaceListFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const WorkspaceListRequest,
        out_response: *mut WorkspaceListResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type WorkspaceSearchFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const WorkspaceSearchRequest,
        out_response: *mut WorkspaceSearchResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type WorkspaceApplyPatchFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const WorkspaceApplyPatchRequest,
        out_response: *mut WorkspaceApplyPatchResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type WorkspaceWriteFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const WorkspaceWriteRequest,
        out_response: *mut WorkspaceWriteResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type WorkspaceRevertFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const WorkspaceRevertRequest,
        out_response: *mut WorkspaceRevertResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type WorkspaceMkdirFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const WorkspaceMkdirRequest,
        out_response: *mut WorkspaceMkdirResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type WorkspaceDeleteFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const WorkspaceDeleteRequest,
        out_response: *mut WorkspaceDeleteResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type WorkspaceRenameFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const WorkspaceRenameRequest,
        out_response: *mut WorkspaceRenameResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type WorkspaceCopyFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const WorkspaceCopyRequest,
        out_response: *mut WorkspaceCopyResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type WorkspaceDiffFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const WorkspaceDiffRequest,
        out_response: *mut WorkspaceDiffResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type WorkspaceWatchStartFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const WorkspaceWatchStartRequest,
        out_response: *mut WorkspaceWatchStartResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type WorkspaceWatchStopFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const WorkspaceWatchStopRequest,
        out_response: *mut WorkspaceWatchStopResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub trait WorkspaceDriver {
    fn stat(
        &self,
        request: &WorkspaceStatRequest,
        call: &CallInfoV1,
    ) -> Result<WorkspaceStatResponse, Status>;

    fn read(
        &self,
        request: &WorkspaceReadRequest,
        call: &CallInfoV1,
    ) -> Result<WorkspaceReadResponse, Status>;

    fn list(
        &self,
        request: &WorkspaceListRequest,
        call: &CallInfoV1,
    ) -> Result<WorkspaceListResponse, Status>;

    fn search(
        &self,
        request: &WorkspaceSearchRequest,
        call: &CallInfoV1,
    ) -> Result<WorkspaceSearchResponse, Status>;

    fn apply_patch(
        &mut self,
        request: &WorkspaceApplyPatchRequest,
        call: &CallInfoV1,
    ) -> Result<WorkspaceApplyPatchResponse, Status>;

    fn write(
        &mut self,
        request: &WorkspaceWriteRequest,
        call: &CallInfoV1,
    ) -> Result<WorkspaceWriteResponse, Status>;

    fn revert(
        &mut self,
        request: &WorkspaceRevertRequest,
        call: &CallInfoV1,
    ) -> Result<WorkspaceRevertResponse, Status>;

    fn mkdir(
        &mut self,
        request: &WorkspaceMkdirRequest,
        call: &CallInfoV1,
    ) -> Result<WorkspaceMkdirResponse, Status>;

    fn delete(
        &mut self,
        request: &WorkspaceDeleteRequest,
        call: &CallInfoV1,
    ) -> Result<WorkspaceDeleteResponse, Status>;

    fn rename(
        &mut self,
        request: &WorkspaceRenameRequest,
        call: &CallInfoV1,
    ) -> Result<WorkspaceRenameResponse, Status>;

    fn copy(
        &mut self,
        request: &WorkspaceCopyRequest,
        call: &CallInfoV1,
    ) -> Result<WorkspaceCopyResponse, Status>;

    fn diff(
        &self,
        request: &WorkspaceDiffRequest,
        call: &CallInfoV1,
    ) -> Result<WorkspaceDiffResponse, Status>;

    fn watch_start(
        &mut self,
        request: &WorkspaceWatchStartRequest,
        call: &CallInfoV1,
    ) -> Result<WorkspaceWatchStartResponse, Status>;

    fn watch_stop(
        &mut self,
        request: &WorkspaceWatchStopRequest,
        call: &CallInfoV1,
    ) -> Result<WorkspaceWatchStopResponse, Status>;
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WorkspaceOpsV1 {
    pub struct_size: u32,
    pub abi_major: u32,
    pub abi_minor: u32,
    pub stat: WorkspaceStatFn,
    pub read: WorkspaceReadFn,
    pub list: WorkspaceListFn,
    pub search: WorkspaceSearchFn,
    pub apply_patch: WorkspaceApplyPatchFn,
    pub write: WorkspaceWriteFn,
    pub revert: WorkspaceRevertFn,
    pub mkdir: WorkspaceMkdirFn,
    pub delete: WorkspaceDeleteFn,
    pub rename: WorkspaceRenameFn,
    pub copy: WorkspaceCopyFn,
    pub diff: WorkspaceDiffFn,
    pub watch_start: WorkspaceWatchStartFn,
    pub watch_stop: WorkspaceWatchStopFn,
}

pub struct WorkspaceRunner<'a> {
    ops: *const WorkspaceOpsV1,
    instance: *mut c_void,
    _marker: std::marker::PhantomData<&'a crate::PluginInstance>,
}

impl<'a> WorkspaceRunner<'a> {
    pub unsafe fn from_raw(
        ops: *const WorkspaceOpsV1,
        instance: *mut c_void,
    ) -> Result<WorkspaceRunner<'static>, Status> {
        let Some(ops_ref) = (unsafe { ops.as_ref() }) else {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        };
        super::runner::validate_header(ops_ref.struct_size, ops_ref.abi_major)?;
        if instance.is_null() {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        }
        Ok(WorkspaceRunner {
            ops,
            instance,
            _marker: std::marker::PhantomData,
        })
    }

    fn op<F: Copy>(&self, offset: usize) -> Option<F> {
        unsafe { super::runner::op_at::<F>(self.ops.cast::<u8>(), (*self.ops).struct_size, offset) }
    }

    pub fn stat(
        &self,
        request: &crate::WorkspaceStatRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceStatResponse, Status> {
        let Some(Some(f)) = self.op::<WorkspaceStatFn>(std::mem::offset_of!(WorkspaceOpsV1, stat))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn read(
        &self,
        request: &crate::WorkspaceReadRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceReadResponse, Status> {
        let Some(Some(f)) = self.op::<WorkspaceReadFn>(std::mem::offset_of!(WorkspaceOpsV1, read))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn list(
        &self,
        request: &crate::WorkspaceListRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceListResponse, Status> {
        let Some(Some(f)) = self.op::<WorkspaceListFn>(std::mem::offset_of!(WorkspaceOpsV1, list))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn search(
        &self,
        request: &crate::WorkspaceSearchRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceSearchResponse, Status> {
        let Some(Some(f)) =
            self.op::<WorkspaceSearchFn>(std::mem::offset_of!(WorkspaceOpsV1, search))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn apply_patch(
        &self,
        request: &crate::WorkspaceApplyPatchRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceApplyPatchResponse, Status> {
        let Some(Some(f)) =
            self.op::<WorkspaceApplyPatchFn>(std::mem::offset_of!(WorkspaceOpsV1, apply_patch))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn write(
        &self,
        request: &crate::WorkspaceWriteRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceWriteResponse, Status> {
        let Some(Some(f)) =
            self.op::<WorkspaceWriteFn>(std::mem::offset_of!(WorkspaceOpsV1, write))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn revert(
        &self,
        request: &crate::WorkspaceRevertRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceRevertResponse, Status> {
        let Some(Some(f)) =
            self.op::<WorkspaceRevertFn>(std::mem::offset_of!(WorkspaceOpsV1, revert))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn mkdir(
        &self,
        request: &crate::WorkspaceMkdirRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceMkdirResponse, Status> {
        let Some(Some(f)) =
            self.op::<WorkspaceMkdirFn>(std::mem::offset_of!(WorkspaceOpsV1, mkdir))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn delete(
        &self,
        request: &crate::WorkspaceDeleteRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceDeleteResponse, Status> {
        let Some(Some(f)) =
            self.op::<WorkspaceDeleteFn>(std::mem::offset_of!(WorkspaceOpsV1, delete))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn rename(
        &self,
        request: &crate::WorkspaceRenameRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceRenameResponse, Status> {
        let Some(Some(f)) =
            self.op::<WorkspaceRenameFn>(std::mem::offset_of!(WorkspaceOpsV1, rename))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn copy(
        &self,
        request: &crate::WorkspaceCopyRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceCopyResponse, Status> {
        let Some(Some(f)) = self.op::<WorkspaceCopyFn>(std::mem::offset_of!(WorkspaceOpsV1, copy))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn diff(
        &self,
        request: &crate::WorkspaceDiffRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceDiffResponse, Status> {
        let Some(Some(f)) = self.op::<WorkspaceDiffFn>(std::mem::offset_of!(WorkspaceOpsV1, diff))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn watch_start(
        &self,
        request: &crate::WorkspaceWatchStartRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceWatchStartResponse, Status> {
        let Some(Some(f)) =
            self.op::<WorkspaceWatchStartFn>(std::mem::offset_of!(WorkspaceOpsV1, watch_start))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn watch_stop(
        &self,
        request: &crate::WorkspaceWatchStopRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceWatchStopResponse, Status> {
        let Some(Some(f)) =
            self.op::<WorkspaceWatchStopFn>(std::mem::offset_of!(WorkspaceOpsV1, watch_stop))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }
}

impl WorkspaceDriver for WorkspaceRunner<'_> {
    fn stat(
        &self,
        request: &crate::WorkspaceStatRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceStatResponse, Status> {
        let Some(Some(f)) = self.op::<WorkspaceStatFn>(std::mem::offset_of!(WorkspaceOpsV1, stat))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn read(
        &self,
        request: &crate::WorkspaceReadRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceReadResponse, Status> {
        let Some(Some(f)) = self.op::<WorkspaceReadFn>(std::mem::offset_of!(WorkspaceOpsV1, read))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn list(
        &self,
        request: &crate::WorkspaceListRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceListResponse, Status> {
        let Some(Some(f)) = self.op::<WorkspaceListFn>(std::mem::offset_of!(WorkspaceOpsV1, list))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn search(
        &self,
        request: &crate::WorkspaceSearchRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceSearchResponse, Status> {
        let Some(Some(f)) =
            self.op::<WorkspaceSearchFn>(std::mem::offset_of!(WorkspaceOpsV1, search))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn apply_patch(
        &mut self,
        request: &crate::WorkspaceApplyPatchRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceApplyPatchResponse, Status> {
        let Some(Some(f)) =
            self.op::<WorkspaceApplyPatchFn>(std::mem::offset_of!(WorkspaceOpsV1, apply_patch))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn write(
        &mut self,
        request: &crate::WorkspaceWriteRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceWriteResponse, Status> {
        let Some(Some(f)) =
            self.op::<WorkspaceWriteFn>(std::mem::offset_of!(WorkspaceOpsV1, write))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn revert(
        &mut self,
        request: &crate::WorkspaceRevertRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceRevertResponse, Status> {
        let Some(Some(f)) =
            self.op::<WorkspaceRevertFn>(std::mem::offset_of!(WorkspaceOpsV1, revert))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn mkdir(
        &mut self,
        request: &crate::WorkspaceMkdirRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceMkdirResponse, Status> {
        let Some(Some(f)) =
            self.op::<WorkspaceMkdirFn>(std::mem::offset_of!(WorkspaceOpsV1, mkdir))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn delete(
        &mut self,
        request: &crate::WorkspaceDeleteRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceDeleteResponse, Status> {
        let Some(Some(f)) =
            self.op::<WorkspaceDeleteFn>(std::mem::offset_of!(WorkspaceOpsV1, delete))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn rename(
        &mut self,
        request: &crate::WorkspaceRenameRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceRenameResponse, Status> {
        let Some(Some(f)) =
            self.op::<WorkspaceRenameFn>(std::mem::offset_of!(WorkspaceOpsV1, rename))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn copy(
        &mut self,
        request: &crate::WorkspaceCopyRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceCopyResponse, Status> {
        let Some(Some(f)) = self.op::<WorkspaceCopyFn>(std::mem::offset_of!(WorkspaceOpsV1, copy))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn diff(
        &self,
        request: &crate::WorkspaceDiffRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceDiffResponse, Status> {
        let Some(Some(f)) = self.op::<WorkspaceDiffFn>(std::mem::offset_of!(WorkspaceOpsV1, diff))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn watch_start(
        &mut self,
        request: &crate::WorkspaceWatchStartRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceWatchStartResponse, Status> {
        let Some(Some(f)) =
            self.op::<WorkspaceWatchStartFn>(std::mem::offset_of!(WorkspaceOpsV1, watch_start))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn watch_stop(
        &mut self,
        request: &crate::WorkspaceWatchStopRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceWatchStopResponse, Status> {
        let Some(Some(f)) =
            self.op::<WorkspaceWatchStopFn>(std::mem::offset_of!(WorkspaceOpsV1, watch_stop))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }
}

use std::ffi::c_void;

use crate::{
    CallInfoV1, CreateFn, DescribeFn, DestroyFn, Status, WorkspaceApplyPatchRequest,
    WorkspaceApplyPatchResponse, WorkspaceCopyRequest, WorkspaceCopyResponse,
    WorkspaceDeleteRequest, WorkspaceDeleteResponse, WorkspaceDiffRequest, WorkspaceDiffResponse,
    WorkspaceListRequest, WorkspaceListResponse, WorkspaceMkdirRequest, WorkspaceMkdirResponse,
    WorkspaceReadRequest, WorkspaceReadResponse, WorkspaceRenameRequest, WorkspaceRenameResponse,
    WorkspaceRevertRequest, WorkspaceRevertResponse, WorkspaceSearchRequest,
    WorkspaceSearchResponse, WorkspaceStatRequest, WorkspaceStatResponse,
    WorkspaceWatchStartRequest, WorkspaceWatchStartResponse, WorkspaceWatchStopRequest,
    WorkspaceWatchStopResponse, WorkspaceWriteRequest, WorkspaceWriteResponse,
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
    pub describe: DescribeFn,
    pub create: CreateFn,
    pub destroy: DestroyFn,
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

pub struct WorkspaceRunner {
    ops: *const WorkspaceOpsV1,
    plugin: *mut c_void,
}

impl WorkspaceRunner {
    pub unsafe fn new(ops: *const WorkspaceOpsV1, plugin: *mut c_void) -> Result<Self, Status> {
        let Some(ops_ref) = (unsafe { ops.as_ref() }) else {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        };
        super::runner::validate(
            ops_ref.struct_size,
            ops_ref.abi_major,
            std::mem::size_of::<WorkspaceOpsV1>() as u32,
        )?;
        if plugin.is_null() {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        }
        Ok(Self { ops, plugin })
    }

    pub unsafe fn create(
        ops: *const WorkspaceOpsV1,
        host: &crate::HostOpsV1,
        config: &crate::Value,
    ) -> Result<Self, Status> {
        let Some(ops_ref) = (unsafe { ops.as_ref() }) else {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        };
        super::runner::validate(
            ops_ref.struct_size,
            ops_ref.abi_major,
            std::mem::size_of::<WorkspaceOpsV1>() as u32,
        )?;
        let plugin = unsafe { super::runner::create(ops_ref.create, host, config) }?;
        Ok(Self { ops, plugin })
    }

    pub fn describe(&self, host: &crate::HostOpsV1) -> Result<crate::PluginDescriptor, Status> {
        unsafe { super::runner::describe((*self.ops).describe, host) }
    }

    pub fn stat(
        &self,
        request: &crate::WorkspaceStatRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceStatResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).stat, self.plugin, request, call) }
    }

    pub fn read(
        &self,
        request: &crate::WorkspaceReadRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceReadResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).read, self.plugin, request, call) }
    }

    pub fn list(
        &self,
        request: &crate::WorkspaceListRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceListResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).list, self.plugin, request, call) }
    }

    pub fn search(
        &self,
        request: &crate::WorkspaceSearchRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceSearchResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).search, self.plugin, request, call) }
    }

    pub fn apply_patch(
        &self,
        request: &crate::WorkspaceApplyPatchRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceApplyPatchResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).apply_patch, self.plugin, request, call) }
    }

    pub fn write(
        &self,
        request: &crate::WorkspaceWriteRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceWriteResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).write, self.plugin, request, call) }
    }

    pub fn revert(
        &self,
        request: &crate::WorkspaceRevertRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceRevertResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).revert, self.plugin, request, call) }
    }

    pub fn mkdir(
        &self,
        request: &crate::WorkspaceMkdirRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceMkdirResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).mkdir, self.plugin, request, call) }
    }

    pub fn delete(
        &self,
        request: &crate::WorkspaceDeleteRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceDeleteResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).delete, self.plugin, request, call) }
    }

    pub fn rename(
        &self,
        request: &crate::WorkspaceRenameRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceRenameResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).rename, self.plugin, request, call) }
    }

    pub fn copy(
        &self,
        request: &crate::WorkspaceCopyRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceCopyResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).copy, self.plugin, request, call) }
    }

    pub fn diff(
        &self,
        request: &crate::WorkspaceDiffRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceDiffResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).diff, self.plugin, request, call) }
    }

    pub fn watch_start(
        &self,
        request: &crate::WorkspaceWatchStartRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceWatchStartResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).watch_start, self.plugin, request, call) }
    }

    pub fn watch_stop(
        &self,
        request: &crate::WorkspaceWatchStopRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceWatchStopResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).watch_stop, self.plugin, request, call) }
    }

    pub fn destroy(self) {
        unsafe { super::runner::destroy((*self.ops).destroy, self.plugin) }
    }
}

pub struct WorkspaceBridge {
    ops: *const WorkspaceOpsV1,
    driver: *mut dyn WorkspaceDriver,
}

impl WorkspaceBridge {
    pub unsafe fn new(
        ops: *const WorkspaceOpsV1,
        driver: *mut dyn WorkspaceDriver,
    ) -> Result<Self, Status> {
        let Some(ops_ref) = (unsafe { ops.as_ref() }) else {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        };
        super::runner::validate(
            ops_ref.struct_size,
            ops_ref.abi_major,
            std::mem::size_of::<WorkspaceOpsV1>() as u32,
        )?;
        if (driver as *mut c_void).is_null() {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        }
        Ok(Self { ops, driver })
    }

    pub fn ops(&self) -> *const WorkspaceOpsV1 {
        self.ops
    }

    pub fn driver(&self) -> *mut dyn WorkspaceDriver {
        self.driver
    }
}

impl WorkspaceDriver for WorkspaceBridge {
    fn stat(
        &self,
        request: &crate::WorkspaceStatRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceStatResponse, Status> {
        unsafe {
            super::runner::call_in_out((*self.ops).stat, self.driver as *mut c_void, request, call)
        }
    }

    fn read(
        &self,
        request: &crate::WorkspaceReadRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceReadResponse, Status> {
        unsafe {
            super::runner::call_in_out((*self.ops).read, self.driver as *mut c_void, request, call)
        }
    }

    fn list(
        &self,
        request: &crate::WorkspaceListRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceListResponse, Status> {
        unsafe {
            super::runner::call_in_out((*self.ops).list, self.driver as *mut c_void, request, call)
        }
    }

    fn search(
        &self,
        request: &crate::WorkspaceSearchRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceSearchResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).search,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }

    fn apply_patch(
        &mut self,
        request: &crate::WorkspaceApplyPatchRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceApplyPatchResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).apply_patch,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }

    fn write(
        &mut self,
        request: &crate::WorkspaceWriteRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceWriteResponse, Status> {
        unsafe {
            super::runner::call_in_out((*self.ops).write, self.driver as *mut c_void, request, call)
        }
    }

    fn revert(
        &mut self,
        request: &crate::WorkspaceRevertRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceRevertResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).revert,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }

    fn mkdir(
        &mut self,
        request: &crate::WorkspaceMkdirRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceMkdirResponse, Status> {
        unsafe {
            super::runner::call_in_out((*self.ops).mkdir, self.driver as *mut c_void, request, call)
        }
    }

    fn delete(
        &mut self,
        request: &crate::WorkspaceDeleteRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceDeleteResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).delete,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }

    fn rename(
        &mut self,
        request: &crate::WorkspaceRenameRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceRenameResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).rename,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }

    fn copy(
        &mut self,
        request: &crate::WorkspaceCopyRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceCopyResponse, Status> {
        unsafe {
            super::runner::call_in_out((*self.ops).copy, self.driver as *mut c_void, request, call)
        }
    }

    fn diff(
        &self,
        request: &crate::WorkspaceDiffRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceDiffResponse, Status> {
        unsafe {
            super::runner::call_in_out((*self.ops).diff, self.driver as *mut c_void, request, call)
        }
    }

    fn watch_start(
        &mut self,
        request: &crate::WorkspaceWatchStartRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceWatchStartResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).watch_start,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }

    fn watch_stop(
        &mut self,
        request: &crate::WorkspaceWatchStopRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::WorkspaceWatchStopResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).watch_stop,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }
}

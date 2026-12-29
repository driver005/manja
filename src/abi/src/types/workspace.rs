use crate::{OptU32, OptU64, Str};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WorkspaceEntry {
    pub path: Str,
    pub kind: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WorkspaceStatRequest {
    pub path: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WorkspaceStatResponse {
    pub path: Str,
    pub exists: bool,
    pub size: OptU64,
    pub version: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WorkspaceReadRequest {
    pub path: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WorkspaceReadResponse {
    pub path: Str,
    pub content: Str,
    pub version: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WorkspaceListRequest {
    pub root: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WorkspaceListResponse {
    pub entries: *const WorkspaceEntry,
    pub entries_len: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WorkspaceSearchRequest {
    pub root: Str,
    pub query: Str,
    pub limit: OptU32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WorkspaceSearchResponse {
    pub entries: *const WorkspaceEntry,
    pub entries_len: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WorkspaceApplyPatchRequest {
    pub path: Str,
    pub patch: Str,
    pub expected_version: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WorkspaceApplyPatchResponse {
    pub path: Str,
    pub version: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WorkspaceWriteRequest {
    pub path: Str,
    pub content: Str,
    pub expected_version: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WorkspaceWriteResponse {
    pub path: Str,
    pub version: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WorkspaceRevertRequest {
    pub path: Str,
    pub version: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WorkspaceRevertResponse {
    pub path: Str,
    pub version: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WorkspaceMkdirRequest {
    pub path: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WorkspaceMkdirResponse {
    pub path: Str,
    pub created: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WorkspaceDeleteRequest {
    pub path: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WorkspaceDeleteResponse {
    pub deleted: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WorkspaceRenameRequest {
    pub from: Str,
    pub to: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WorkspaceRenameResponse {
    pub from: Str,
    pub to: Str,
    pub renamed: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WorkspaceCopyRequest {
    pub from: Str,
    pub to: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WorkspaceCopyResponse {
    pub from: Str,
    pub to: Str,
    pub copied: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WorkspaceDiffRequest {
    pub path: Str,
    pub base: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WorkspaceDiffResponse {
    pub path: Str,
    pub diff: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WorkspaceWatchStartRequest {
    pub root: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WorkspaceWatchStartResponse {
    pub watch_id: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WorkspaceWatchStopRequest {
    pub watch_id: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WorkspaceWatchStopResponse {
    pub stopped: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkspaceWatchKind {
    Created = 0,
    Modified = 1,
    Deleted = 2,
    Renamed = 3,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WorkspaceWatchEvent {
    pub watch_id: Str,
    pub kind: WorkspaceWatchKind,
    pub path: Str,
}

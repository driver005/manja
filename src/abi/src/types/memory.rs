use crate::{KeyValue, OptF32, OptU32, Str};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MemoryRecord {
    pub namespace: Str,
    pub id: Str,
    pub text: Str,
    pub metadata: *const KeyValue,
    pub metadata_len: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MemoryHit {
    pub record: MemoryRecord,
    pub score: OptF32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MemoryPutRequest {
    pub namespace: Str,
    pub id: Str,
    pub text: Str,
    pub metadata: *const KeyValue,
    pub metadata_len: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MemoryPutResponse {
    pub id: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MemoryGetRequest {
    pub namespace: Str,
    pub id: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MemoryGetResponse {
    pub record: *const MemoryRecord,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MemoryQueryRequest {
    pub namespace: Str,
    pub query: Str,
    pub limit: OptU32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MemoryQueryResponse {
    pub hits: *const MemoryHit,
    pub hits_len: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MemoryDeleteRequest {
    pub namespace: Str,
    pub id: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MemoryDeleteResponse {
    pub deleted: bool,
}

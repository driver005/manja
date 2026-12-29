use crate::{KeyValue, OptF32, OptU32, Str};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ContextRequest {
    pub query: Str,
    pub token_budget: OptU32,
    pub limit: OptU32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ContextItem {
    pub id: Str,
    pub title: Str,
    pub content: Str,
    pub source: Str,
    pub score: OptF32,
    pub metadata: *const KeyValue,
    pub metadata_len: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ContextResponse {
    pub items: *const ContextItem,
    pub items_len: usize,
}

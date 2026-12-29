use crate::{KeyValue, OptU32, Str};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KgNode {
    pub id: Str,
    pub kind: Str,
    pub properties: *const KeyValue,
    pub properties_len: usize,
    pub namespace: Str,
    pub provenance: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KgEdge {
    pub id: Str,
    pub from: Str,
    pub to: Str,
    pub relation: Str,
    pub properties: *const KeyValue,
    pub properties_len: usize,
    pub namespace: Str,
    pub provenance: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KgPath {
    pub nodes: *const KgNode,
    pub nodes_len: usize,
    pub edges: *const KgEdge,
    pub edges_len: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KgGetNodeRequest {
    pub namespace: Str,
    pub id: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KgGetNodeResponse {
    pub node: *const KgNode,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KgUpsertNodesRequest {
    pub namespace: Str,
    pub nodes: *const KgNode,
    pub nodes_len: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KgUpsertNodesResponse {
    pub count: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KgUpsertEdgesRequest {
    pub namespace: Str,
    pub edges: *const KgEdge,
    pub edges_len: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KgUpsertEdgesResponse {
    pub count: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KgDeleteRequest {
    pub namespace: Str,
    pub id: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KgDeleteResponse {
    pub deleted: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KgQueryRequest {
    pub namespace: Str,
    pub query: Str,
    pub limit: OptU32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KgQueryResponse {
    pub nodes: *const KgNode,
    pub nodes_len: usize,
    pub edges: *const KgEdge,
    pub edges_len: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KgNeighborsRequest {
    pub namespace: Str,
    pub id: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KgNeighborsResponse {
    pub nodes: *const KgNode,
    pub nodes_len: usize,
    pub edges: *const KgEdge,
    pub edges_len: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KgTraverseRequest {
    pub namespace: Str,
    pub start: Str,
    pub depth: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KgTraverseResponse {
    pub paths: *const KgPath,
    pub paths_len: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KgProvenance {
    pub source: Str,
    pub session_id: crate::SessionId,
    pub turn_id: crate::TurnId,
    pub call_id: crate::CallId,
    pub created_at_unix_ms: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KgSchema {
    pub name: Str,
    pub version: crate::Version,
    pub node_kinds: *const Str,
    pub node_kinds_len: usize,
    pub edge_kinds: *const Str,
    pub edge_kinds_len: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KgSchemaGetRequest {
    pub namespace: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KgSchemaGetResponse {
    pub schema: KgSchema,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KgSchemaSetRequest {
    pub namespace: Str,
    pub schema: KgSchema,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KgSchemaSetResponse {
    pub saved: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KgBeginTxRequest {
    pub namespace: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KgBeginTxResponse {
    pub transaction_id: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KgCommitTxRequest {
    pub transaction_id: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KgCommitTxResponse {
    pub committed: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KgRollbackTxRequest {
    pub transaction_id: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KgRollbackTxResponse {
    pub rolled_back: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KgDeleteNamespaceRequest {
    pub namespace: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KgDeleteNamespaceResponse {
    pub deleted: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KgExportRequest {
    pub namespace: Str,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KgExportResponse {
    pub data: crate::Bytes,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KgImportRequest {
    pub namespace: Str,
    pub data: crate::Bytes,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KgImportResponse {
    pub nodes: u64,
    pub edges: u64,
}

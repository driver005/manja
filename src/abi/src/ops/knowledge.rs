use std::ffi::c_void;

use crate::{
    CallInfoV1, KgBeginTxRequest, KgBeginTxResponse, KgCommitTxRequest, KgCommitTxResponse,
    KgDeleteNamespaceRequest, KgDeleteNamespaceResponse, KgDeleteRequest, KgDeleteResponse,
    KgExportRequest, KgExportResponse, KgGetNodeRequest, KgGetNodeResponse, KgImportRequest,
    KgImportResponse, KgNeighborsRequest, KgNeighborsResponse, KgQueryRequest, KgQueryResponse,
    KgRollbackTxRequest, KgRollbackTxResponse, KgSchemaGetRequest, KgSchemaGetResponse,
    KgSchemaSetRequest, KgSchemaSetResponse, KgTraverseRequest, KgTraverseResponse,
    KgUpsertEdgesRequest, KgUpsertEdgesResponse, KgUpsertNodesRequest, KgUpsertNodesResponse,
    Status,
};

pub type KgGetNodeFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const KgGetNodeRequest,
        out_response: *mut KgGetNodeResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type KgUpsertNodesFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const KgUpsertNodesRequest,
        out_response: *mut KgUpsertNodesResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type KgUpsertEdgesFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const KgUpsertEdgesRequest,
        out_response: *mut KgUpsertEdgesResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type KgDeleteFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const KgDeleteRequest,
        out_response: *mut KgDeleteResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type KgQueryFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const KgQueryRequest,
        out_response: *mut KgQueryResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type KgNeighborsFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const KgNeighborsRequest,
        out_response: *mut KgNeighborsResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type KgTraverseFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const KgTraverseRequest,
        out_response: *mut KgTraverseResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type KgSchemaGetFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const KgSchemaGetRequest,
        out_response: *mut KgSchemaGetResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type KgSchemaSetFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const KgSchemaSetRequest,
        out_response: *mut KgSchemaSetResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type KgBeginTxFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const KgBeginTxRequest,
        out_response: *mut KgBeginTxResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type KgCommitTxFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const KgCommitTxRequest,
        out_response: *mut KgCommitTxResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type KgRollbackTxFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const KgRollbackTxRequest,
        out_response: *mut KgRollbackTxResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type KgDeleteNamespaceFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const KgDeleteNamespaceRequest,
        out_response: *mut KgDeleteNamespaceResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type KgExportFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const KgExportRequest,
        out_response: *mut KgExportResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub type KgImportFn = Option<
    unsafe extern "C" fn(
        plugin: *mut c_void,
        request: *const KgImportRequest,
        out_response: *mut KgImportResponse,
        call: *const CallInfoV1,
        status: *mut Status,
    ),
>;

pub trait KnowledgeDriver {
    fn get_node(
        &self,
        request: &KgGetNodeRequest,
        call: &CallInfoV1,
    ) -> Result<KgGetNodeResponse, Status>;

    fn upsert_nodes(
        &mut self,
        request: &KgUpsertNodesRequest,
        call: &CallInfoV1,
    ) -> Result<KgUpsertNodesResponse, Status>;

    fn upsert_edges(
        &mut self,
        request: &KgUpsertEdgesRequest,
        call: &CallInfoV1,
    ) -> Result<KgUpsertEdgesResponse, Status>;

    fn delete(
        &mut self,
        request: &KgDeleteRequest,
        call: &CallInfoV1,
    ) -> Result<KgDeleteResponse, Status>;

    fn query(&self, request: &KgQueryRequest, call: &CallInfoV1)
    -> Result<KgQueryResponse, Status>;

    fn neighbors(
        &self,
        request: &KgNeighborsRequest,
        call: &CallInfoV1,
    ) -> Result<KgNeighborsResponse, Status>;

    fn traverse(
        &self,
        request: &KgTraverseRequest,
        call: &CallInfoV1,
    ) -> Result<KgTraverseResponse, Status>;

    fn get_schema(
        &self,
        request: &KgSchemaGetRequest,
        call: &CallInfoV1,
    ) -> Result<KgSchemaGetResponse, Status>;

    fn set_schema(
        &mut self,
        request: &KgSchemaSetRequest,
        call: &CallInfoV1,
    ) -> Result<KgSchemaSetResponse, Status>;

    fn begin_tx(
        &mut self,
        request: &KgBeginTxRequest,
        call: &CallInfoV1,
    ) -> Result<KgBeginTxResponse, Status>;

    fn commit_tx(
        &mut self,
        request: &KgCommitTxRequest,
        call: &CallInfoV1,
    ) -> Result<KgCommitTxResponse, Status>;

    fn rollback_tx(
        &mut self,
        request: &KgRollbackTxRequest,
        call: &CallInfoV1,
    ) -> Result<KgRollbackTxResponse, Status>;

    fn delete_namespace(
        &mut self,
        request: &KgDeleteNamespaceRequest,
        call: &CallInfoV1,
    ) -> Result<KgDeleteNamespaceResponse, Status>;

    fn export(
        &self,
        request: &KgExportRequest,
        call: &CallInfoV1,
    ) -> Result<KgExportResponse, Status>;

    fn import(
        &mut self,
        request: &KgImportRequest,
        call: &CallInfoV1,
    ) -> Result<KgImportResponse, Status>;
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KnowledgeOpsV1 {
    pub struct_size: u32,
    pub abi_major: u32,
    pub abi_minor: u32,
    pub get_node: KgGetNodeFn,
    pub upsert_nodes: KgUpsertNodesFn,
    pub upsert_edges: KgUpsertEdgesFn,
    pub delete: KgDeleteFn,
    pub query: KgQueryFn,
    pub neighbors: KgNeighborsFn,
    pub traverse: KgTraverseFn,
    pub get_schema: KgSchemaGetFn,
    pub set_schema: KgSchemaSetFn,
    pub begin_tx: KgBeginTxFn,
    pub commit_tx: KgCommitTxFn,
    pub rollback_tx: KgRollbackTxFn,
    pub delete_namespace: KgDeleteNamespaceFn,
    pub export: KgExportFn,
    pub import: KgImportFn,
}

pub struct KnowledgeRunner<'a> {
    ops: *const KnowledgeOpsV1,
    instance: *mut c_void,
    _marker: std::marker::PhantomData<&'a crate::PluginInstance>,
}

impl<'a> KnowledgeRunner<'a> {
    pub unsafe fn from_raw(
        ops: *const KnowledgeOpsV1,
        instance: *mut c_void,
    ) -> Result<KnowledgeRunner<'static>, Status> {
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
        Ok(KnowledgeRunner {
            ops,
            instance,
            _marker: std::marker::PhantomData,
        })
    }

    fn op<F: Copy>(&self, offset: usize) -> Option<F> {
        unsafe { super::runner::op_at::<F>(self.ops.cast::<u8>(), (*self.ops).struct_size, offset) }
    }

    pub fn get_node(
        &self,
        request: &crate::KgGetNodeRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgGetNodeResponse, Status> {
        let Some(Some(f)) = self.op::<KgGetNodeFn>(std::mem::offset_of!(KnowledgeOpsV1, get_node))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn upsert_nodes(
        &self,
        request: &crate::KgUpsertNodesRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgUpsertNodesResponse, Status> {
        let Some(Some(f)) =
            self.op::<KgUpsertNodesFn>(std::mem::offset_of!(KnowledgeOpsV1, upsert_nodes))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn upsert_edges(
        &self,
        request: &crate::KgUpsertEdgesRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgUpsertEdgesResponse, Status> {
        let Some(Some(f)) =
            self.op::<KgUpsertEdgesFn>(std::mem::offset_of!(KnowledgeOpsV1, upsert_edges))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn delete(
        &self,
        request: &crate::KgDeleteRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgDeleteResponse, Status> {
        let Some(Some(f)) = self.op::<KgDeleteFn>(std::mem::offset_of!(KnowledgeOpsV1, delete))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn query(
        &self,
        request: &crate::KgQueryRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgQueryResponse, Status> {
        let Some(Some(f)) = self.op::<KgQueryFn>(std::mem::offset_of!(KnowledgeOpsV1, query))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn neighbors(
        &self,
        request: &crate::KgNeighborsRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgNeighborsResponse, Status> {
        let Some(Some(f)) =
            self.op::<KgNeighborsFn>(std::mem::offset_of!(KnowledgeOpsV1, neighbors))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn traverse(
        &self,
        request: &crate::KgTraverseRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgTraverseResponse, Status> {
        let Some(Some(f)) = self.op::<KgTraverseFn>(std::mem::offset_of!(KnowledgeOpsV1, traverse))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn get_schema(
        &self,
        request: &crate::KgSchemaGetRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgSchemaGetResponse, Status> {
        let Some(Some(f)) =
            self.op::<KgSchemaGetFn>(std::mem::offset_of!(KnowledgeOpsV1, get_schema))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn set_schema(
        &self,
        request: &crate::KgSchemaSetRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgSchemaSetResponse, Status> {
        let Some(Some(f)) =
            self.op::<KgSchemaSetFn>(std::mem::offset_of!(KnowledgeOpsV1, set_schema))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn begin_tx(
        &self,
        request: &crate::KgBeginTxRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgBeginTxResponse, Status> {
        let Some(Some(f)) = self.op::<KgBeginTxFn>(std::mem::offset_of!(KnowledgeOpsV1, begin_tx))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn commit_tx(
        &self,
        request: &crate::KgCommitTxRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgCommitTxResponse, Status> {
        let Some(Some(f)) =
            self.op::<KgCommitTxFn>(std::mem::offset_of!(KnowledgeOpsV1, commit_tx))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn rollback_tx(
        &self,
        request: &crate::KgRollbackTxRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgRollbackTxResponse, Status> {
        let Some(Some(f)) =
            self.op::<KgRollbackTxFn>(std::mem::offset_of!(KnowledgeOpsV1, rollback_tx))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn delete_namespace(
        &self,
        request: &crate::KgDeleteNamespaceRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgDeleteNamespaceResponse, Status> {
        let Some(Some(f)) =
            self.op::<KgDeleteNamespaceFn>(std::mem::offset_of!(KnowledgeOpsV1, delete_namespace))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn export(
        &self,
        request: &crate::KgExportRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgExportResponse, Status> {
        let Some(Some(f)) = self.op::<KgExportFn>(std::mem::offset_of!(KnowledgeOpsV1, export))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    pub fn import(
        &self,
        request: &crate::KgImportRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgImportResponse, Status> {
        let Some(Some(f)) = self.op::<KgImportFn>(std::mem::offset_of!(KnowledgeOpsV1, import))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }
}

impl KnowledgeDriver for KnowledgeRunner<'_> {
    fn get_node(
        &self,
        request: &crate::KgGetNodeRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgGetNodeResponse, Status> {
        let Some(Some(f)) = self.op::<KgGetNodeFn>(std::mem::offset_of!(KnowledgeOpsV1, get_node))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn upsert_nodes(
        &mut self,
        request: &crate::KgUpsertNodesRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgUpsertNodesResponse, Status> {
        let Some(Some(f)) =
            self.op::<KgUpsertNodesFn>(std::mem::offset_of!(KnowledgeOpsV1, upsert_nodes))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn upsert_edges(
        &mut self,
        request: &crate::KgUpsertEdgesRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgUpsertEdgesResponse, Status> {
        let Some(Some(f)) =
            self.op::<KgUpsertEdgesFn>(std::mem::offset_of!(KnowledgeOpsV1, upsert_edges))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn delete(
        &mut self,
        request: &crate::KgDeleteRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgDeleteResponse, Status> {
        let Some(Some(f)) = self.op::<KgDeleteFn>(std::mem::offset_of!(KnowledgeOpsV1, delete))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn query(
        &self,
        request: &crate::KgQueryRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgQueryResponse, Status> {
        let Some(Some(f)) = self.op::<KgQueryFn>(std::mem::offset_of!(KnowledgeOpsV1, query))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn neighbors(
        &self,
        request: &crate::KgNeighborsRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgNeighborsResponse, Status> {
        let Some(Some(f)) =
            self.op::<KgNeighborsFn>(std::mem::offset_of!(KnowledgeOpsV1, neighbors))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn traverse(
        &self,
        request: &crate::KgTraverseRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgTraverseResponse, Status> {
        let Some(Some(f)) = self.op::<KgTraverseFn>(std::mem::offset_of!(KnowledgeOpsV1, traverse))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn get_schema(
        &self,
        request: &crate::KgSchemaGetRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgSchemaGetResponse, Status> {
        let Some(Some(f)) =
            self.op::<KgSchemaGetFn>(std::mem::offset_of!(KnowledgeOpsV1, get_schema))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn set_schema(
        &mut self,
        request: &crate::KgSchemaSetRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgSchemaSetResponse, Status> {
        let Some(Some(f)) =
            self.op::<KgSchemaSetFn>(std::mem::offset_of!(KnowledgeOpsV1, set_schema))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn begin_tx(
        &mut self,
        request: &crate::KgBeginTxRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgBeginTxResponse, Status> {
        let Some(Some(f)) = self.op::<KgBeginTxFn>(std::mem::offset_of!(KnowledgeOpsV1, begin_tx))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn commit_tx(
        &mut self,
        request: &crate::KgCommitTxRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgCommitTxResponse, Status> {
        let Some(Some(f)) =
            self.op::<KgCommitTxFn>(std::mem::offset_of!(KnowledgeOpsV1, commit_tx))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn rollback_tx(
        &mut self,
        request: &crate::KgRollbackTxRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgRollbackTxResponse, Status> {
        let Some(Some(f)) =
            self.op::<KgRollbackTxFn>(std::mem::offset_of!(KnowledgeOpsV1, rollback_tx))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn delete_namespace(
        &mut self,
        request: &crate::KgDeleteNamespaceRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgDeleteNamespaceResponse, Status> {
        let Some(Some(f)) =
            self.op::<KgDeleteNamespaceFn>(std::mem::offset_of!(KnowledgeOpsV1, delete_namespace))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn export(
        &self,
        request: &crate::KgExportRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgExportResponse, Status> {
        let Some(Some(f)) = self.op::<KgExportFn>(std::mem::offset_of!(KnowledgeOpsV1, export))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }

    fn import(
        &mut self,
        request: &crate::KgImportRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgImportResponse, Status> {
        let Some(Some(f)) = self.op::<KgImportFn>(std::mem::offset_of!(KnowledgeOpsV1, import))
        else {
            return Err(super::runner::error_status(crate::StatusCode::Unsupported));
        };
        unsafe { super::runner::call_in_out(Some(f), self.instance, request, call) }
    }
}

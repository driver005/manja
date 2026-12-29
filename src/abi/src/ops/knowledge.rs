use std::ffi::c_void;

use crate::{
    CallInfoV1, CreateFn, DescribeFn, DestroyFn, KgBeginTxRequest, KgBeginTxResponse,
    KgCommitTxRequest, KgCommitTxResponse, KgDeleteNamespaceRequest, KgDeleteNamespaceResponse,
    KgDeleteRequest, KgDeleteResponse, KgExportRequest, KgExportResponse, KgGetNodeRequest,
    KgGetNodeResponse, KgImportRequest, KgImportResponse, KgNeighborsRequest, KgNeighborsResponse,
    KgQueryRequest, KgQueryResponse, KgRollbackTxRequest, KgRollbackTxResponse, KgSchemaGetRequest,
    KgSchemaGetResponse, KgSchemaSetRequest, KgSchemaSetResponse, KgTraverseRequest,
    KgTraverseResponse, KgUpsertEdgesRequest, KgUpsertEdgesResponse, KgUpsertNodesRequest,
    KgUpsertNodesResponse, Status,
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
    pub describe: DescribeFn,
    pub create: CreateFn,
    pub destroy: DestroyFn,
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

pub struct KnowledgeRunner {
    ops: *const KnowledgeOpsV1,
    plugin: *mut c_void,
}

impl KnowledgeRunner {
    pub unsafe fn new(ops: *const KnowledgeOpsV1, plugin: *mut c_void) -> Result<Self, Status> {
        let Some(ops_ref) = (unsafe { ops.as_ref() }) else {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        };
        super::runner::validate(
            ops_ref.struct_size,
            ops_ref.abi_major,
            std::mem::size_of::<KnowledgeOpsV1>() as u32,
        )?;
        if plugin.is_null() {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        }
        Ok(Self { ops, plugin })
    }

    pub unsafe fn create(
        ops: *const KnowledgeOpsV1,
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
            std::mem::size_of::<KnowledgeOpsV1>() as u32,
        )?;
        let plugin = unsafe { super::runner::create(ops_ref.create, host, config) }?;
        Ok(Self { ops, plugin })
    }

    pub fn describe(&self, host: &crate::HostOpsV1) -> Result<crate::PluginDescriptor, Status> {
        unsafe { super::runner::describe((*self.ops).describe, host) }
    }

    pub fn get_node(
        &self,
        request: &crate::KgGetNodeRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgGetNodeResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).get_node, self.plugin, request, call) }
    }

    pub fn upsert_nodes(
        &self,
        request: &crate::KgUpsertNodesRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgUpsertNodesResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).upsert_nodes, self.plugin, request, call) }
    }

    pub fn upsert_edges(
        &self,
        request: &crate::KgUpsertEdgesRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgUpsertEdgesResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).upsert_edges, self.plugin, request, call) }
    }

    pub fn delete(
        &self,
        request: &crate::KgDeleteRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgDeleteResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).delete, self.plugin, request, call) }
    }

    pub fn query(
        &self,
        request: &crate::KgQueryRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgQueryResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).query, self.plugin, request, call) }
    }

    pub fn neighbors(
        &self,
        request: &crate::KgNeighborsRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgNeighborsResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).neighbors, self.plugin, request, call) }
    }

    pub fn traverse(
        &self,
        request: &crate::KgTraverseRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgTraverseResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).traverse, self.plugin, request, call) }
    }

    pub fn get_schema(
        &self,
        request: &crate::KgSchemaGetRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgSchemaGetResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).get_schema, self.plugin, request, call) }
    }

    pub fn set_schema(
        &self,
        request: &crate::KgSchemaSetRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgSchemaSetResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).set_schema, self.plugin, request, call) }
    }

    pub fn begin_tx(
        &self,
        request: &crate::KgBeginTxRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgBeginTxResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).begin_tx, self.plugin, request, call) }
    }

    pub fn commit_tx(
        &self,
        request: &crate::KgCommitTxRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgCommitTxResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).commit_tx, self.plugin, request, call) }
    }

    pub fn rollback_tx(
        &self,
        request: &crate::KgRollbackTxRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgRollbackTxResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).rollback_tx, self.plugin, request, call) }
    }

    pub fn delete_namespace(
        &self,
        request: &crate::KgDeleteNamespaceRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgDeleteNamespaceResponse, Status> {
        unsafe {
            super::runner::call_in_out((*self.ops).delete_namespace, self.plugin, request, call)
        }
    }

    pub fn export(
        &self,
        request: &crate::KgExportRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgExportResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).export, self.plugin, request, call) }
    }

    pub fn import(
        &self,
        request: &crate::KgImportRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgImportResponse, Status> {
        unsafe { super::runner::call_in_out((*self.ops).import, self.plugin, request, call) }
    }

    pub fn destroy(self) {
        unsafe { super::runner::destroy((*self.ops).destroy, self.plugin) }
    }
}

pub struct KnowledgeBridge {
    ops: *const KnowledgeOpsV1,
    driver: *mut dyn KnowledgeDriver,
}

impl KnowledgeBridge {
    pub unsafe fn new(
        ops: *const KnowledgeOpsV1,
        driver: *mut dyn KnowledgeDriver,
    ) -> Result<Self, Status> {
        let Some(ops_ref) = (unsafe { ops.as_ref() }) else {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        };
        super::runner::validate(
            ops_ref.struct_size,
            ops_ref.abi_major,
            std::mem::size_of::<KnowledgeOpsV1>() as u32,
        )?;
        if (driver as *mut c_void).is_null() {
            return Err(super::runner::error_status(
                crate::StatusCode::InvalidArgument,
            ));
        }
        Ok(Self { ops, driver })
    }

    pub fn ops(&self) -> *const KnowledgeOpsV1 {
        self.ops
    }

    pub fn driver(&self) -> *mut dyn KnowledgeDriver {
        self.driver
    }
}

impl KnowledgeDriver for KnowledgeBridge {
    fn get_node(
        &self,
        request: &crate::KgGetNodeRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgGetNodeResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).get_node,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }

    fn upsert_nodes(
        &mut self,
        request: &crate::KgUpsertNodesRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgUpsertNodesResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).upsert_nodes,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }

    fn upsert_edges(
        &mut self,
        request: &crate::KgUpsertEdgesRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgUpsertEdgesResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).upsert_edges,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }

    fn delete(
        &mut self,
        request: &crate::KgDeleteRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgDeleteResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).delete,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }

    fn query(
        &self,
        request: &crate::KgQueryRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgQueryResponse, Status> {
        unsafe {
            super::runner::call_in_out((*self.ops).query, self.driver as *mut c_void, request, call)
        }
    }

    fn neighbors(
        &self,
        request: &crate::KgNeighborsRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgNeighborsResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).neighbors,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }

    fn traverse(
        &self,
        request: &crate::KgTraverseRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgTraverseResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).traverse,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }

    fn get_schema(
        &self,
        request: &crate::KgSchemaGetRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgSchemaGetResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).get_schema,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }

    fn set_schema(
        &mut self,
        request: &crate::KgSchemaSetRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgSchemaSetResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).set_schema,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }

    fn begin_tx(
        &mut self,
        request: &crate::KgBeginTxRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgBeginTxResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).begin_tx,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }

    fn commit_tx(
        &mut self,
        request: &crate::KgCommitTxRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgCommitTxResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).commit_tx,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }

    fn rollback_tx(
        &mut self,
        request: &crate::KgRollbackTxRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgRollbackTxResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).rollback_tx,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }

    fn delete_namespace(
        &mut self,
        request: &crate::KgDeleteNamespaceRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgDeleteNamespaceResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).delete_namespace,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }

    fn export(
        &self,
        request: &crate::KgExportRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgExportResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).export,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }

    fn import(
        &mut self,
        request: &crate::KgImportRequest,
        call: &crate::CallInfoV1,
    ) -> Result<crate::KgImportResponse, Status> {
        unsafe {
            super::runner::call_in_out(
                (*self.ops).import,
                self.driver as *mut c_void,
                request,
                call,
            )
        }
    }
}

use std::sync::{Arc, OnceLock, Weak};

use abi::{
    AbiConvert, DocumentCall, DocumentReply, DocumentService, HostGlue, HostHandler,
    ManjaDocumentServiceV1, ManjaHostApiV1, ManjaLanguageServiceV1, ManjaStatus, ManjaString,
    ManjaSyntaxServiceV1, ServiceVtable,
};

use crate::error::RuntimeError;

use super::{LogEntry, SharedHostState};

/// Per-plugin host context stored behind the C ABI `host` pointer.
pub(crate) struct HostContext {
    pub(crate) plugin_id: String,
    pub(super) shared: Weak<SharedHostState>,
    self_weak: OnceLock<Weak<Self>>,
}

unsafe impl Send for HostContext {}

unsafe impl Sync for HostContext {}

impl HostContext {
    pub(crate) fn new(plugin_id: String, shared: &Arc<SharedHostState>) -> Arc<Self> {
        let context = Arc::new(Self {
            plugin_id,
            shared: Arc::downgrade(shared),
            self_weak: OnceLock::new(),
        });
        let _ = context.self_weak.set(Arc::downgrade(&context));
        context
    }

    /// Consumes the context and releases its shared-state references.
    #[allow(dead_code)]
    pub(crate) fn destroy(self) {
        let Self {
            plugin_id,
            shared,
            self_weak,
        } = self;
        drop(self_weak);
        drop(shared);
        drop(plugin_id);
    }

    pub(crate) fn api_for(context: &Arc<Self>) -> ManjaHostApiV1 {
        // SAFETY: callers keep `context` alive through the owning PluginHost or
        // ServiceEntry for as long as the returned table can be invoked.
        unsafe { HostGlue::<Self>::with_handler(Arc::as_ptr(context).cast_mut()) }
    }

    pub(super) fn shared_upgrade(&self) -> Option<Arc<SharedHostState>> {
        self.shared.upgrade()
    }

    pub(super) fn clone_context_arc(&self) -> Option<Arc<Self>> {
        self.self_weak.get().and_then(Weak::upgrade)
    }

    fn normalize_status(status: i32) -> i32 {
        if (ManjaStatus::PLUGIN..=ManjaStatus::OK).contains(&status) {
            status
        } else {
            ManjaStatus::INTERNAL
        }
    }

    fn service_error_status(error: RuntimeError) -> i32 {
        match error {
            RuntimeError::PluginStatus { status, .. } => Self::normalize_status(status),
            error => error.status(),
        }
    }

    fn register_service<S: ServiceVtable + 'static>(
        &self,
        shared: &SharedHostState,
        vtable: S,
    ) -> i32 {
        let Some(context) = self.clone_context_arc() else {
            return ManjaStatus::INVALID_STATE;
        };
        let host_api = Self::api_for(&context);
        match shared.register_service(self.plugin_id.clone(), context, host_api, vtable) {
            Ok(()) => ManjaStatus::OK,
            Err(status) => status,
        }
    }
}

impl HostHandler for HostContext {
    fn log(&self, level: i32, message: ManjaString) {
        let Some(shared) = self.shared_upgrade() else {
            return;
        };
        // SAFETY: message is borrowed for this call.
        let text = match unsafe { AbiConvert::string("message", message) } {
            Ok(text) => text,
            Err(_) => "<invalid log message>".to_owned(),
        };
        let mut logs = shared
            .logs
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        logs.push(LogEntry::new(level, Some(self.plugin_id.clone()), text));
    }

    fn register_language_service(&self, service: *const ManjaLanguageServiceV1) -> i32 {
        let Some(shared) = self.shared_upgrade() else {
            return ManjaStatus::INVALID_STATE;
        };
        // SAFETY: service vtable is borrowed for this callback.
        let vtable = match unsafe { ManjaLanguageServiceV1::to_rust(service) } {
            Ok(vtable) => vtable,
            Err(error) => return error.status(),
        };
        self.register_service(&shared, vtable)
    }

    fn register_syntax_service(&self, service: *const ManjaSyntaxServiceV1) -> i32 {
        let Some(shared) = self.shared_upgrade() else {
            return ManjaStatus::INVALID_STATE;
        };
        // SAFETY: service vtable is borrowed for this callback.
        let vtable = match unsafe { ManjaSyntaxServiceV1::to_rust(service) } {
            Ok(vtable) => vtable,
            Err(error) => return error.status(),
        };
        self.register_service(&shared, vtable)
    }

    fn register_document_service(&self, service: *const ManjaDocumentServiceV1) -> i32 {
        let Some(shared) = self.shared_upgrade() else {
            return ManjaStatus::INVALID_STATE;
        };
        // SAFETY: service vtable is borrowed for this callback.
        let vtable = match unsafe { ManjaDocumentServiceV1::to_rust(service) } {
            Ok(vtable) => vtable,
            Err(error) => return error.status(),
        };
        self.register_service(&shared, vtable)
    }

    fn document_length(&self, document: u64, version: u64, out_length: *mut u64) -> i32 {
        if out_length.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        let Some(shared) = self.shared_upgrade() else {
            return ManjaStatus::INVALID_STATE;
        };
        let Some(service) = shared.service::<DocumentService>() else {
            return ManjaStatus::INVALID_STATE;
        };
        let result = service.compute(DocumentCall::Length { document, version });
        match result {
            Ok(DocumentReply::Length(length)) => {
                // SAFETY: out_length was checked non-null above.
                unsafe { out_length.write(length) };
                ManjaStatus::OK
            }
            Ok(DocumentReply::Read(_)) => ManjaStatus::INTERNAL,
            Err(error) => Self::service_error_status(error),
        }
    }

    fn document_read(
        &self,
        document: u64,
        version: u64,
        offset: u64,
        buffer: *mut u8,
        capacity: usize,
        out_written: *mut usize,
    ) -> i32 {
        if out_written.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        if capacity > 0 && buffer.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        let Some(shared) = self.shared_upgrade() else {
            return ManjaStatus::INVALID_STATE;
        };
        let Some(service) = shared.service::<DocumentService>() else {
            return ManjaStatus::INVALID_STATE;
        };
        if !service.is_available() {
            return ManjaStatus::INVALID_STATE;
        }
        // SAFETY: out_written was checked non-null.
        unsafe { out_written.write(0) };
        let result = service.compute(DocumentCall::Read {
            document,
            version,
            offset,
            capacity,
        });
        let bytes = match result {
            Ok(DocumentReply::Read(bytes)) => bytes,
            Ok(DocumentReply::Length(_)) => return ManjaStatus::INTERNAL,
            Err(error) => return Self::service_error_status(error),
        };
        if bytes.len() > capacity {
            return ManjaStatus::INTERNAL;
        }
        if !bytes.is_empty() {
            // SAFETY: buffer is non-null for non-zero capacity and the reply
            // length was checked against capacity above.
            unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), buffer, bytes.len()) };
        }
        // SAFETY: out_written was checked non-null.
        unsafe { out_written.write(bytes.len()) };
        ManjaStatus::OK
    }
}

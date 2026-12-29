use std::sync::{Arc, OnceLock, Weak};

use abi::{
    AbiConvert, HostGlue, HostHandler, ManjaDocumentServiceV1, ManjaHostApiV1,
    ManjaLanguageDescriptorV1, ManjaStatus, ManjaString, ManjaSyntaxServiceV1,
};

use crate::language::LanguageSlot;

use super::{DocumentServiceEntry, LogEntry, ServiceEntry, SharedHostState};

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

    fn register_language(&self, language: *const ManjaLanguageDescriptorV1) -> i32 {
        let Some(shared) = self.shared_upgrade() else {
            return ManjaStatus::INVALID_STATE;
        };
        // SAFETY: descriptor is borrowed for this callback.
        let slot = match unsafe { LanguageSlot::from_ffi(language) } {
            Ok(slot) => slot,
            Err(status) => return status,
        };
        let mut registry = shared
            .languages
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match registry.register(slot, &self.plugin_id) {
            Ok(()) => ManjaStatus::OK,
            Err(status) => status,
        }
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
        let mut guard = shared
            .syntax_service
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if guard.is_some() {
            return ManjaStatus::ALREADY_EXISTS;
        }
        let Some(context_arc) = self.clone_context_arc() else {
            return ManjaStatus::INVALID_STATE;
        };
        let host_api = Self::api_for(&context_arc);
        let entry = Arc::new(ServiceEntry::new(
            self.plugin_id.clone(),
            context_arc,
            host_api,
            vtable,
        ));
        *guard = Some(entry);
        ManjaStatus::OK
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
        let mut guard = shared
            .document_service
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if guard.is_some() {
            return ManjaStatus::ALREADY_EXISTS;
        }
        *guard = Some(Arc::new(DocumentServiceEntry::new(
            self.plugin_id.clone(),
            vtable,
        )));
        ManjaStatus::OK
    }

    fn find_language(
        &self,
        language_id: ManjaString,
        out_language: *mut *const ManjaLanguageDescriptorV1,
    ) -> i32 {
        if out_language.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        let Some(shared) = self.shared_upgrade() else {
            return ManjaStatus::INVALID_STATE;
        };
        // SAFETY: query string is borrowed for this callback.
        let id = match unsafe { AbiConvert::string("language_id", language_id) } {
            Ok(id) => id,
            Err(error) => return error.status(),
        };
        if id.is_empty() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        let registry = shared
            .languages
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(entry) = registry.get(&id) else {
            return ManjaStatus::NOT_FOUND;
        };
        let pointer = entry.descriptor_pointer();
        // SAFETY: out_language is validated non-null; descriptor storage is
        // kept alive for the runtime lifetime.
        unsafe { out_language.write(pointer) };
        ManjaStatus::OK
    }

    fn document_length(&self, document: u64, version: u64, out_length: *mut u64) -> i32 {
        if out_length.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        let Some(shared) = self.shared_upgrade() else {
            return ManjaStatus::INVALID_STATE;
        };
        let Some(entry) = shared.document_service() else {
            return ManjaStatus::INVALID_STATE;
        };
        entry.length(document, version, out_length)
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
        let Some(entry) = shared.document_service() else {
            return ManjaStatus::INVALID_STATE;
        };
        // SAFETY: out_written was checked non-null.
        unsafe { out_written.write(0) };
        let status = entry.read(document, version, offset, buffer, capacity, out_written);
        if status != ManjaStatus::OK {
            return status;
        }
        // SAFETY: out_written was checked non-null and initialized above.
        let written = unsafe { *out_written };
        if written > capacity {
            // SAFETY: out_written was checked non-null.
            unsafe { out_written.write(0) };
            return ManjaStatus::INTERNAL;
        }
        ManjaStatus::OK
    }
}

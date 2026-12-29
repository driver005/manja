//! Host state, registries, and C ABI callbacks.

use std::ffi::c_void;
use std::mem;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock, Weak};

use wrapper::{
    ManjaHostApiV1, ManjaLanguageDescriptorV1, ManjaStatus, ManjaString, ManjaSyntaxServiceV1,
    PluginAbi,
};

use crate::abi::{AbiReader, SyntaxServiceReader};
use crate::document::{DocumentProvider, InMemoryDocumentProvider};
use crate::language::{LanguageInfo, LanguageRegistry, StoredLanguage};

/// One captured host log line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogEntry {
    pub level: i32,
    pub plugin_id: Option<String>,
    pub message: String,
}

/// Document provider slot: built-in in-memory storage or a host-supplied provider.
enum ProviderSlot {
    InMemory(Arc<InMemoryDocumentProvider>),
    Custom(Arc<dyn DocumentProvider>),
}

impl ProviderSlot {
    fn provider(&self) -> Arc<dyn DocumentProvider> {
        match self {
            Self::InMemory(provider) => {
                let provider: Arc<dyn DocumentProvider> = provider.clone();
                provider
            }
            Self::Custom(provider) => Arc::clone(provider),
        }
    }

    fn is_same_in_memory(&self, expected: &Arc<InMemoryDocumentProvider>) -> bool {
        match self {
            Self::InMemory(provider) => Arc::ptr_eq(provider, expected),
            Self::Custom(_) => false,
        }
    }
}

/// Shared host storage accessed by callbacks from any thread.
pub(crate) struct SharedHostState {
    languages: RwLock<LanguageRegistry>,
    #[allow(clippy::vec_box)]
    retired_languages: Mutex<Vec<Box<StoredLanguage>>>,
    syntax_service: RwLock<Option<Arc<ServiceEntry>>>,
    provider: RwLock<ProviderSlot>,
    logs: Mutex<Vec<LogEntry>>,
}

impl SharedHostState {
    pub(crate) fn new(documents: Arc<InMemoryDocumentProvider>) -> Self {
        Self {
            languages: RwLock::new(LanguageRegistry::new()),
            retired_languages: Mutex::new(Vec::new()),
            syntax_service: RwLock::new(None),
            provider: RwLock::new(ProviderSlot::InMemory(documents)),
            logs: Mutex::new(Vec::new()),
        }
    }

    pub(crate) fn set_document_provider(&self, provider: Arc<dyn DocumentProvider>) {
        let mut guard = self
            .provider
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *guard = ProviderSlot::Custom(provider);
    }

    pub(crate) fn ensure_in_memory(
        &self,
        expected: &Arc<InMemoryDocumentProvider>,
    ) -> Result<(), i32> {
        let guard = self
            .provider
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if guard.is_same_in_memory(expected) {
            Ok(())
        } else {
            Err(ManjaStatus::INVALID_STATE)
        }
    }

    pub(crate) fn provider(&self) -> Arc<dyn DocumentProvider> {
        let guard = self
            .provider
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.provider()
    }

    pub(crate) fn languages(&self) -> Vec<LanguageInfo> {
        let guard = self
            .languages
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.infos()
    }

    pub(crate) fn language_by_id(&self, id: &str) -> Option<LanguageInfo> {
        let guard = self
            .languages
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.get(id).map(|entry| entry.info.clone())
    }

    pub(crate) fn language_by_path(&self, path: &std::path::Path) -> Option<LanguageInfo> {
        let guard = self
            .languages
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.find_by_path(path).map(|entry| entry.info.clone())
    }

    pub(crate) fn language_by_extension(&self, extension: &str) -> Option<LanguageInfo> {
        let guard = self
            .languages
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard
            .find_by_extension(extension)
            .map(|entry| entry.info.clone())
    }

    pub(crate) fn logs(&self) -> Vec<LogEntry> {
        let guard = self
            .logs
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.clone()
    }

    pub(crate) fn clear_logs(&self) {
        let mut guard = self
            .logs
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.clear();
    }

    pub(crate) fn syntax_service(&self) -> Option<Arc<ServiceEntry>> {
        let guard = self
            .syntax_service
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.clone()
    }

    pub(crate) fn cleanup_plugin(&self, plugin_id: &str) {
        let removed = {
            let mut languages = self
                .languages
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            languages.remove_owner(plugin_id)
        };
        if !removed.is_empty() {
            let mut retired = self
                .retired_languages
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            retired.extend(removed);
        }
        let removed_service = {
            let mut guard = self
                .syntax_service
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let matches = guard
                .as_ref()
                .is_some_and(|entry| entry.plugin_id == plugin_id);
            if matches { guard.take() } else { None }
        };
        if let Some(service) = removed_service {
            service.active.store(false, Ordering::Release);
        }
    }

    pub(crate) fn clear_registrations(&self) {
        let removed = {
            let mut languages = self
                .languages
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            languages.drain_all()
        };
        if !removed.is_empty() {
            let mut retired = self
                .retired_languages
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            retired.extend(removed);
        }
        let removed_service = {
            let mut guard = self
                .syntax_service
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            guard.take()
        };
        if let Some(service) = removed_service {
            service.active.store(false, Ordering::Release);
        }
    }
}

/// Per-plugin host context stored behind the C ABI `host` pointer.
pub(crate) struct HostContext {
    pub(crate) plugin_id: String,
    shared: Weak<SharedHostState>,
}

// SAFETY: HostContext only contains immutable metadata and a weak reference to
// the thread-safe shared state.
unsafe impl Send for HostContext {}
unsafe impl Sync for HostContext {}

impl HostContext {
    pub(crate) fn new(plugin_id: String, shared: &Arc<SharedHostState>) -> Arc<Self> {
        Arc::new(Self {
            plugin_id,
            shared: Arc::downgrade(shared),
        })
    }

    pub(crate) fn api_for(context: &Arc<Self>) -> ManjaHostApiV1 {
        ManjaHostApiV1 {
            struct_size: mem::size_of::<ManjaHostApiV1>() as u32,
            abi_major: PluginAbi::MAJOR,
            abi_minor: PluginAbi::MINOR,
            host: Arc::as_ptr(context).cast_mut().cast::<c_void>(),
            log: Some(Self::log),
            register_language: Some(Self::register_language),
            register_syntax_service: Some(Self::register_syntax_service),
            find_language: Some(Self::find_language),
            document_length: Some(Self::document_length),
            document_read: Some(Self::document_read),
        }
    }

    fn shared_upgrade(&self) -> Option<Arc<SharedHostState>> {
        self.shared.upgrade()
    }

    fn guarded(host: *mut c_void, operation: impl FnOnce(&Self) -> i32) -> i32 {
        if host.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        // SAFETY: host pointers are created from Arc::as_ptr and kept alive by
        // the plugin record or service record for the duration of the call.
        let context = unsafe { &*host.cast::<HostContext>() };
        match catch_unwind(AssertUnwindSafe(|| operation(context))) {
            Ok(status) => status,
            Err(_) => ManjaStatus::INTERNAL,
        }
    }

    // SAFETY: called only with a pointer created from an Arc<HostContext>
    // allocation that is still alive.
    unsafe fn clone_context_arc(pointer: *const Self) -> Arc<Self> {
        unsafe {
            Arc::increment_strong_count(pointer);
            Arc::from_raw(pointer)
        }
    }

    // SAFETY: called from the C ABI with a borrowed host pointer.
    pub(crate) unsafe extern "C" fn log(host: *mut c_void, level: i32, message: ManjaString) {
        if host.is_null() {
            return;
        }
        let _ = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: host pointer is valid for the callback duration.
            let context = unsafe { &*host.cast::<HostContext>() };
            let Some(shared) = context.shared_upgrade() else {
                return;
            };
            // SAFETY: message is borrowed for this call.
            let text = match unsafe { AbiReader::string(message, "log.message") } {
                Ok(text) => text,
                Err(_) => "<invalid log message>".to_owned(),
            };
            let mut logs = shared
                .logs
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            logs.push(LogEntry {
                level,
                plugin_id: Some(context.plugin_id.clone()),
                message: text,
            });
        }));
    }

    // SAFETY: called from the C ABI with a borrowed host pointer.
    pub(crate) unsafe extern "C" fn register_language(
        host: *mut c_void,
        language: *const ManjaLanguageDescriptorV1,
    ) -> i32 {
        Self::guarded(host, |context| {
            let Some(shared) = context.shared_upgrade() else {
                return ManjaStatus::INVALID_STATE;
            };
            // SAFETY: descriptor is borrowed for this callback.
            let stored = match unsafe { StoredLanguage::from_ffi(&context.plugin_id, language) } {
                Ok(stored) => stored,
                Err(status) => return status,
            };
            let mut registry = shared
                .languages
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            match registry.register(stored) {
                Ok(()) => ManjaStatus::OK,
                Err(status) => status,
            }
        })
    }

    // SAFETY: called from the C ABI with a borrowed host pointer.
    pub(crate) unsafe extern "C" fn register_syntax_service(
        host: *mut c_void,
        service: *const ManjaSyntaxServiceV1,
    ) -> i32 {
        let raw_context = host.cast::<HostContext>();
        Self::guarded(host, |context| {
            let Some(shared) = context.shared_upgrade() else {
                return ManjaStatus::INVALID_STATE;
            };
            // SAFETY: service vtable is borrowed for this callback.
            let vtable = match unsafe { SyntaxServiceReader::read(service) } {
                Ok(vtable) => vtable,
                Err(status) => return status,
            };
            let mut guard = shared
                .syntax_service
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if guard.is_some() {
                return ManjaStatus::ALREADY_EXISTS;
            }
            // SAFETY: raw_context came from Arc::as_ptr of the context.
            let context_arc = unsafe { Self::clone_context_arc(raw_context) };
            let host_api = Self::api_for(&context_arc);
            let entry = Arc::new(ServiceEntry {
                plugin_id: context.plugin_id.clone(),
                _host_context: context_arc,
                host_api,
                vtable,
                active: AtomicBool::new(true),
            });
            *guard = Some(entry);
            ManjaStatus::OK
        })
    }

    // SAFETY: called from the C ABI with a borrowed host pointer.
    pub(crate) unsafe extern "C" fn find_language(
        host: *mut c_void,
        language_id: ManjaString,
        out_language: *mut *const ManjaLanguageDescriptorV1,
    ) -> i32 {
        Self::guarded(host, |context| {
            if out_language.is_null() {
                return ManjaStatus::INVALID_ARGUMENT;
            }
            let Some(shared) = context.shared_upgrade() else {
                return ManjaStatus::INVALID_STATE;
            };
            // SAFETY: query string is borrowed for this callback.
            let id = match unsafe { AbiReader::string(language_id, "find_language.id") } {
                Ok(id) => id,
                Err(status) => return status,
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
        })
    }

    // SAFETY: called from the C ABI with a borrowed host pointer.
    pub(crate) unsafe extern "C" fn document_length(
        host: *mut c_void,
        document: u64,
        version: u64,
        out_length: *mut u64,
    ) -> i32 {
        Self::guarded(host, |context| {
            if out_length.is_null() {
                return ManjaStatus::INVALID_ARGUMENT;
            }
            let Some(shared) = context.shared_upgrade() else {
                return ManjaStatus::INVALID_STATE;
            };
            let provider = shared.provider();
            match provider.length(document, version) {
                Ok(length) => {
                    // SAFETY: out_length was checked non-null.
                    unsafe { out_length.write(length) };
                    ManjaStatus::OK
                }
                Err(error) => error.status(),
            }
        })
    }

    // SAFETY: called from the C ABI with a borrowed host pointer.
    pub(crate) unsafe extern "C" fn document_read(
        host: *mut c_void,
        document: u64,
        version: u64,
        offset: u64,
        buffer: *mut u8,
        capacity: usize,
        out_written: *mut usize,
    ) -> i32 {
        Self::guarded(host, |context| {
            if out_written.is_null() {
                return ManjaStatus::INVALID_ARGUMENT;
            }
            if capacity > 0 && buffer.is_null() {
                return ManjaStatus::INVALID_ARGUMENT;
            }
            let Some(shared) = context.shared_upgrade() else {
                return ManjaStatus::INVALID_STATE;
            };
            let provider = shared.provider();
            let destination: &mut [u8] = if capacity == 0 {
                &mut []
            } else {
                // SAFETY: buffer and capacity describe the caller's writable
                // output buffer for the duration of the call.
                unsafe { std::slice::from_raw_parts_mut(buffer, capacity) }
            };
            match provider.read(document, version, offset, destination) {
                Ok(written) => {
                    if written > capacity {
                        return ManjaStatus::INTERNAL;
                    }
                    // SAFETY: out_written was checked non-null.
                    unsafe { out_written.write(written) };
                    ManjaStatus::OK
                }
                Err(error) => error.status(),
            }
        })
    }
}

/// Registered syntax service plus its stable host API.
pub(crate) struct ServiceEntry {
    pub(crate) plugin_id: String,
    pub(crate) _host_context: Arc<HostContext>,
    pub(crate) host_api: ManjaHostApiV1,
    pub(crate) vtable: ManjaSyntaxServiceV1,
    pub(crate) active: AtomicBool,
}

// SAFETY: plugins are required to make their syntax service callable from
// worker threads; the host API pointers are stable for the service lifetime.
unsafe impl Send for ServiceEntry {}
unsafe impl Sync for ServiceEntry {}

impl ServiceEntry {
    pub(crate) fn is_active(&self) -> bool {
        self.active.load(Ordering::Acquire)
    }
}

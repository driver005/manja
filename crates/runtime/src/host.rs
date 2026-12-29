//! Host state, registries, and generated C ABI callback dispatch.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock, Weak};

use abi::{
    HostGlue, HostHandler, ManjaHostApiV1, ManjaLanguageDescriptorV1, ManjaStatus, ManjaString,
    ManjaSyntaxServiceV1,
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
        // SAFETY: callers keep `context` alive through the owning PluginHost or
        // ServiceEntry for as long as the returned table can be invoked.
        unsafe { HostGlue::<Self>::with_handler(Arc::as_ptr(context).cast_mut()) }
    }

    fn shared_upgrade(&self) -> Option<Arc<SharedHostState>> {
        self.shared.upgrade()
    }

    fn clone_context_arc(&self) -> Arc<Self> {
        let pointer = std::ptr::from_ref(self);
        // SAFETY: HostContext values are only created inside Arc allocations by
        // `new`, and callback references always point at that inner value.
        unsafe {
            Arc::increment_strong_count(pointer);
            Arc::from_raw(pointer)
        }
    }
}

impl HostHandler for HostContext {
    fn log(&self, level: i32, message: ManjaString) {
        let Some(shared) = self.shared_upgrade() else {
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
            plugin_id: Some(self.plugin_id.clone()),
            message: text,
        });
    }

    fn register_language(&self, language: *const ManjaLanguageDescriptorV1) -> i32 {
        let Some(shared) = self.shared_upgrade() else {
            return ManjaStatus::INVALID_STATE;
        };
        // SAFETY: descriptor is borrowed for this callback.
        let stored = match unsafe { StoredLanguage::from_ffi(&self.plugin_id, language) } {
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
    }

    fn register_syntax_service(&self, service: *const ManjaSyntaxServiceV1) -> i32 {
        let Some(shared) = self.shared_upgrade() else {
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
        let context_arc = self.clone_context_arc();
        let host_api = Self::api_for(&context_arc);
        let entry = Arc::new(ServiceEntry {
            plugin_id: self.plugin_id.clone(),
            _host_context: context_arc,
            host_api,
            vtable,
            active: AtomicBool::new(true),
        });
        *guard = Some(entry);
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
    }

    fn document_length(&self, document: u64, version: u64, out_length: *mut u64) -> i32 {
        if out_length.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        let Some(shared) = self.shared_upgrade() else {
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

#[cfg(test)]
mod tests {
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::ptr;

    use abi::{
        ManjaByteRange, ManjaEditDeltaV1, ManjaHighlightSinkV1, ManjaSyntaxSession, PluginAbi,
    };

    use super::*;
    use crate::document::InMemoryDocumentProvider;

    static GRAMMAR_MARKER: u8 = 15;

    struct TestAbi;

    impl TestAbi {
        unsafe extern "C" fn get_grammar() -> *const c_void {
            std::ptr::from_ref(&GRAMMAR_MARKER).cast::<c_void>()
        }

        fn language_descriptor(
            id: ManjaString,
            display_name: ManjaString,
            extensions: &[ManjaString],
        ) -> ManjaLanguageDescriptorV1 {
            let mut descriptor = ManjaLanguageDescriptorV1::empty();
            descriptor.id = id;
            descriptor.display_name = display_name;
            descriptor.extensions = if extensions.is_empty() {
                ptr::null()
            } else {
                extensions.as_ptr()
            };
            descriptor.extension_count = extensions.len();
            descriptor.get_grammar = Some(Self::get_grammar);
            descriptor
        }

        fn syntax_service() -> ManjaSyntaxServiceV1 {
            ManjaSyntaxServiceV1 {
                struct_size: size_of::<ManjaSyntaxServiceV1>() as u32,
                abi_major: PluginAbi::MAJOR,
                abi_minor: PluginAbi::MINOR,
                instance: ptr::null_mut(),
                create_session: Some(Self::create_session),
                apply_edit: Some(Self::apply_edit),
                highlight: Some(Self::highlight),
                destroy_session: Some(Self::destroy_session),
            }
        }

        unsafe extern "C" fn create_session(
            _instance: *mut c_void,
            _host: *const ManjaHostApiV1,
            _language_id: ManjaString,
            _document: u64,
            _version: u64,
            _out_session: *mut ManjaSyntaxSession,
        ) -> i32 {
            ManjaStatus::OK
        }

        unsafe extern "C" fn apply_edit(
            _instance: *mut c_void,
            _session: ManjaSyntaxSession,
            _document: u64,
            _delta: *const ManjaEditDeltaV1,
        ) -> i32 {
            ManjaStatus::OK
        }

        unsafe extern "C" fn highlight(
            _instance: *mut c_void,
            _session: ManjaSyntaxSession,
            _document: u64,
            _version: u64,
            _range: ManjaByteRange,
            _sink: *const ManjaHighlightSinkV1,
        ) -> i32 {
            ManjaStatus::OK
        }

        unsafe extern "C" fn destroy_session(_instance: *mut c_void, _session: ManjaSyntaxSession) {
        }
    }

    #[derive(Clone, Copy)]
    struct WorkerApi(ManjaHostApiV1);

    // SAFETY: the wrapped table points at the thread-safe HostContext kept
    // alive by the test for the duration of the worker scope.
    unsafe impl Send for WorkerApi {}
    unsafe impl Sync for WorkerApi {}

    impl WorkerApi {
        fn api(self) -> ManjaHostApiV1 {
            self.0
        }
    }

    struct PanickingHandler {
        _marker: u8,
    }

    impl HostHandler for PanickingHandler {
        fn log(&self, _level: i32, _message: ManjaString) {
            panic!("test handler log panic");
        }

        fn register_language(&self, _language: *const ManjaLanguageDescriptorV1) -> i32 {
            panic!("test handler register_language panic");
        }

        fn register_syntax_service(&self, _service: *const ManjaSyntaxServiceV1) -> i32 {
            panic!("test handler register_syntax_service panic");
        }

        fn find_language(
            &self,
            _language_id: ManjaString,
            _out_language: *mut *const ManjaLanguageDescriptorV1,
        ) -> i32 {
            panic!("test handler find_language panic");
        }

        fn document_length(&self, _document: u64, _version: u64, _out_length: *mut u64) -> i32 {
            panic!("test handler document_length panic");
        }

        fn document_read(
            &self,
            _document: u64,
            _version: u64,
            _offset: u64,
            _buffer: *mut u8,
            _capacity: usize,
            _out_written: *mut usize,
        ) -> i32 {
            panic!("test handler document_read panic");
        }
    }

    #[test]
    fn host_api_built_by_glue_fields_and_handler_dispatch() {
        let documents = Arc::new(InMemoryDocumentProvider::new());
        documents.insert(7, 1, b"hello".to_vec());
        let shared = Arc::new(SharedHostState::new(Arc::clone(&documents)));
        let context = HostContext::new("test_plugin".to_owned(), &shared);
        let api = HostContext::api_for(&context);

        assert_eq!(api.struct_size as usize, size_of::<ManjaHostApiV1>());
        assert_eq!(api.abi_major, PluginAbi::MAJOR);
        assert_eq!(api.abi_minor, PluginAbi::MINOR);
        assert_eq!(api.host, Arc::as_ptr(&context).cast_mut().cast::<c_void>());
        let log = api.log.expect("log callback");
        let register_language = api.register_language.expect("register_language callback");
        let register_syntax_service = api
            .register_syntax_service
            .expect("register_syntax_service callback");
        let find_language = api.find_language.expect("find_language callback");
        let document_length = api.document_length.expect("document_length callback");
        let document_read = api.document_read.expect("document_read callback");

        // SAFETY: api.host points to the live HostContext for this test.
        unsafe { log(api.host, 2, ManjaString::from_text("hello")) };
        // SAFETY: invalid borrowed log string is handled by the host callback.
        unsafe {
            log(
                api.host,
                1,
                ManjaString {
                    data: ptr::null(),
                    len: 4,
                },
            );
        }
        assert_eq!(
            shared.logs(),
            vec![
                LogEntry {
                    level: 2,
                    plugin_id: Some("test_plugin".to_owned()),
                    message: "hello".to_owned(),
                },
                LogEntry {
                    level: 1,
                    plugin_id: Some("test_plugin".to_owned()),
                    message: "<invalid log message>".to_owned(),
                },
            ]
        );

        let extensions = [ManjaString::from_bytes(b"tst")];
        let descriptor = TestAbi::language_descriptor(
            ManjaString::from_bytes(b"test"),
            ManjaString::from_bytes(b"Test"),
            &extensions,
        );
        // SAFETY: null descriptor is validated by the runtime callback.
        assert_eq!(
            unsafe { register_language(api.host, ptr::null()) },
            ManjaStatus::INVALID_ARGUMENT
        );
        let mut bad_size = descriptor;
        bad_size.struct_size -= 4;
        // SAFETY: malformed descriptor is validated by the runtime callback.
        assert_eq!(
            unsafe { register_language(api.host, &bad_size) },
            ManjaStatus::ABI_MISMATCH
        );
        let invalid_id = [0xff_u8];
        let bad_utf8 = TestAbi::language_descriptor(
            ManjaString::from_bytes(&invalid_id),
            ManjaString::from_bytes(b"Bad"),
            &extensions,
        );
        // SAFETY: malformed descriptor is validated by the runtime callback.
        assert_eq!(
            unsafe { register_language(api.host, &bad_utf8) },
            ManjaStatus::INVALID_ARGUMENT
        );
        // SAFETY: descriptor is borrowed for the duration of the call.
        assert_eq!(
            unsafe { register_language(api.host, &descriptor) },
            ManjaStatus::OK
        );
        // SAFETY: duplicate descriptor is rejected by the registry.
        assert_eq!(
            unsafe { register_language(api.host, &descriptor) },
            ManjaStatus::ALREADY_EXISTS
        );

        let mut found: *const ManjaLanguageDescriptorV1 = ptr::null();
        // SAFETY: api.host is live and found is writable for this call.
        assert_eq!(
            unsafe { find_language(api.host, ManjaString::from_text("test"), &mut found) },
            ManjaStatus::OK
        );
        assert!(!found.is_null());
        // SAFETY: found points to host-owned descriptor storage.
        assert_eq!(unsafe { (*found).id.as_bytes() }, b"test");
        // SAFETY: unknown language is handled as a status result.
        assert_eq!(
            unsafe { find_language(api.host, ManjaString::from_text("missing"), &mut found,) },
            ManjaStatus::NOT_FOUND
        );
        // SAFETY: null output pointer is validated by the callback.
        assert_eq!(
            unsafe { find_language(api.host, ManjaString::from_text("test"), ptr::null_mut(),) },
            ManjaStatus::INVALID_ARGUMENT
        );
        // SAFETY: empty and malformed query strings are validated.
        assert_eq!(
            unsafe { find_language(api.host, ManjaString::empty(), &mut found) },
            ManjaStatus::INVALID_ARGUMENT
        );
        assert_eq!(
            unsafe {
                find_language(
                    api.host,
                    ManjaString {
                        data: ptr::null(),
                        len: 3,
                    },
                    &mut found,
                )
            },
            ManjaStatus::INVALID_ARGUMENT
        );

        let service = TestAbi::syntax_service();
        // SAFETY: null service pointer is validated by the callback.
        assert_eq!(
            unsafe { register_syntax_service(api.host, ptr::null()) },
            ManjaStatus::INVALID_ARGUMENT
        );
        let mut bad_service = service;
        bad_service.struct_size -= 4;
        // SAFETY: malformed service vtable is validated by the callback.
        assert_eq!(
            unsafe { register_syntax_service(api.host, &bad_service) },
            ManjaStatus::ABI_MISMATCH
        );
        // SAFETY: service vtable is borrowed for the duration of the call.
        assert_eq!(
            unsafe { register_syntax_service(api.host, &service) },
            ManjaStatus::OK
        );
        // SAFETY: duplicate service registration is rejected.
        assert_eq!(
            unsafe { register_syntax_service(api.host, &service) },
            ManjaStatus::ALREADY_EXISTS
        );
        let entry = shared.syntax_service().expect("registered service");
        assert_eq!(entry.plugin_id, "test_plugin");
        assert!(Arc::ptr_eq(&entry._host_context, &context));
        assert_eq!(entry.host_api.host, api.host);
        assert!(entry.host_api.log.is_some());
        assert!(entry.host_api.register_language.is_some());
        assert!(entry.host_api.register_syntax_service.is_some());
        assert!(entry.host_api.find_language.is_some());
        assert!(entry.host_api.document_length.is_some());
        assert!(entry.host_api.document_read.is_some());

        let mut length = 0;
        // SAFETY: api.host is live and length is writable for this call.
        assert_eq!(
            unsafe { document_length(api.host, 7, 1, &mut length) },
            ManjaStatus::OK
        );
        assert_eq!(length, 5);
        // SAFETY: null output pointer is validated by the callback.
        assert_eq!(
            unsafe { document_length(api.host, 7, 1, ptr::null_mut()) },
            ManjaStatus::INVALID_ARGUMENT
        );
        // SAFETY: unknown document and version return documented statuses.
        assert_eq!(
            unsafe { document_length(api.host, 8, 1, &mut length) },
            ManjaStatus::NOT_FOUND
        );
        assert_eq!(
            unsafe { document_length(api.host, 7, 2, &mut length) },
            ManjaStatus::NOT_FOUND
        );

        let mut buffer = [0_u8; 3];
        let mut written = 0;
        // SAFETY: api.host is live and buffer/out_written are writable.
        assert_eq!(
            unsafe {
                document_read(
                    api.host,
                    7,
                    1,
                    1,
                    buffer.as_mut_ptr(),
                    buffer.len(),
                    &mut written,
                )
            },
            ManjaStatus::OK
        );
        assert_eq!(written, 3);
        assert_eq!(&buffer, b"ell");
        let mut written = 99;
        // SAFETY: zero capacity allows a null buffer.
        assert_eq!(
            unsafe { document_read(api.host, 7, 1, 0, ptr::null_mut(), 0, &mut written,) },
            ManjaStatus::OK
        );
        assert_eq!(written, 0);
        // SAFETY: invalid pointers and ranges are rejected without UB.
        assert_eq!(
            unsafe { document_read(api.host, 7, 1, 0, ptr::null_mut(), 1, &mut written,) },
            ManjaStatus::INVALID_ARGUMENT
        );
        assert_eq!(
            unsafe {
                document_read(
                    api.host,
                    7,
                    1,
                    0,
                    buffer.as_mut_ptr(),
                    buffer.len(),
                    ptr::null_mut(),
                )
            },
            ManjaStatus::INVALID_ARGUMENT
        );
        assert_eq!(
            unsafe {
                document_read(
                    api.host,
                    7,
                    1,
                    99,
                    buffer.as_mut_ptr(),
                    buffer.len(),
                    &mut written,
                )
            },
            ManjaStatus::INVALID_ARGUMENT
        );
        assert_eq!(
            unsafe {
                document_read(
                    api.host,
                    8,
                    1,
                    0,
                    buffer.as_mut_ptr(),
                    buffer.len(),
                    &mut written,
                )
            },
            ManjaStatus::NOT_FOUND
        );
        assert_eq!(
            unsafe {
                document_read(
                    api.host,
                    7,
                    2,
                    0,
                    buffer.as_mut_ptr(),
                    buffer.len(),
                    &mut written,
                )
            },
            ManjaStatus::NOT_FOUND
        );

        // SAFETY: null context is rejected by generated trampolines.
        assert_eq!(
            unsafe { register_language(ptr::null_mut(), &descriptor) },
            ManjaStatus::INVALID_ARGUMENT
        );
        assert_eq!(
            unsafe { register_syntax_service(ptr::null_mut(), &service) },
            ManjaStatus::INVALID_ARGUMENT
        );
        assert_eq!(
            unsafe { find_language(ptr::null_mut(), ManjaString::empty(), &mut found) },
            ManjaStatus::INVALID_ARGUMENT
        );
        assert_eq!(
            unsafe { document_length(ptr::null_mut(), 7, 1, &mut length) },
            ManjaStatus::INVALID_ARGUMENT
        );
        assert_eq!(
            unsafe {
                document_read(
                    ptr::null_mut(),
                    7,
                    1,
                    0,
                    buffer.as_mut_ptr(),
                    buffer.len(),
                    &mut written,
                )
            },
            ManjaStatus::INVALID_ARGUMENT
        );
        let log_count = shared.logs().len();
        // SAFETY: null context is ignored by generated void trampoline.
        unsafe { log(ptr::null_mut(), 1, ManjaString::empty()) };
        assert_eq!(shared.logs().len(), log_count);
    }

    #[test]
    fn host_callbacks_are_safe_from_worker_threads() {
        let documents = Arc::new(InMemoryDocumentProvider::new());
        documents.insert(7, 1, b"hello".to_vec());
        let shared = Arc::new(SharedHostState::new(Arc::clone(&documents)));
        let context = HostContext::new("worker_plugin".to_owned(), &shared);
        let api = HostContext::api_for(&context);
        let extensions = [ManjaString::from_bytes(b"tst")];
        let descriptor = TestAbi::language_descriptor(
            ManjaString::from_bytes(b"test"),
            ManjaString::from_bytes(b"Test"),
            &extensions,
        );
        let register_language = api.register_language.expect("register_language callback");
        // SAFETY: api.host is live and descriptor is borrowed for this call.
        assert_eq!(
            unsafe { register_language(api.host, &descriptor) },
            ManjaStatus::OK
        );
        let worker_api = WorkerApi(api);

        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(move || {
                    let api = worker_api.api();
                    for _ in 0..16 {
                        let log = api.log.expect("log callback");
                        // SAFETY: api.host remains live for the scope.
                        unsafe { log(api.host, 1, ManjaString::from_text("worker")) };
                        let document_length =
                            api.document_length.expect("document_length callback");
                        let mut length = 0;
                        // SAFETY: api.host is live and length is writable.
                        assert_eq!(
                            unsafe { document_length(api.host, 7, 1, &mut length) },
                            ManjaStatus::OK
                        );
                        assert_eq!(length, 5);
                        let document_read = api.document_read.expect("document_read callback");
                        let mut buffer = [0_u8; 5];
                        let mut written = 0;
                        // SAFETY: api.host is live and buffer/out_written are writable.
                        assert_eq!(
                            unsafe {
                                document_read(
                                    api.host,
                                    7,
                                    1,
                                    0,
                                    buffer.as_mut_ptr(),
                                    buffer.len(),
                                    &mut written,
                                )
                            },
                            ManjaStatus::OK
                        );
                        assert_eq!(written, 5);
                        assert_eq!(&buffer, b"hello");
                        let find_language = api.find_language.expect("find_language callback");
                        let mut found: *const ManjaLanguageDescriptorV1 = ptr::null();
                        // SAFETY: api.host is live and found is writable.
                        assert_eq!(
                            unsafe {
                                find_language(api.host, ManjaString::from_text("test"), &mut found)
                            },
                            ManjaStatus::OK
                        );
                        assert!(!found.is_null());
                    }
                });
            }
        });
        assert_eq!(shared.logs().len(), 4 * 16);
    }

    #[test]
    fn generated_trampolines_contain_handler_panics() {
        let mut handler = PanickingHandler { _marker: 0 };
        // SAFETY: handler lives for the duration of this test and is not moved.
        let api = unsafe { HostGlue::<PanickingHandler>::with_handler(&mut handler) };
        let log = api.log.expect("log callback");
        let register_language = api.register_language.expect("register_language callback");
        let register_syntax_service = api
            .register_syntax_service
            .expect("register_syntax_service callback");
        let find_language = api.find_language.expect("find_language callback");
        let document_length = api.document_length.expect("document_length callback");
        let document_read = api.document_read.expect("document_read callback");

        // SAFETY: callback panics inside the generated trampoline.
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
            log(api.host, 1, ManjaString::empty());
        }));
        assert!(result.is_ok());
        // SAFETY: callback panics inside the generated trampoline.
        assert_eq!(
            unsafe { register_language(api.host, ptr::null()) },
            ManjaStatus::INTERNAL
        );
        // SAFETY: callback panics inside the generated trampoline.
        assert_eq!(
            unsafe { register_syntax_service(api.host, ptr::null()) },
            ManjaStatus::INTERNAL
        );
        let mut found: *const ManjaLanguageDescriptorV1 = ptr::null();
        // SAFETY: callback panics inside the generated trampoline.
        assert_eq!(
            unsafe { find_language(api.host, ManjaString::empty(), &mut found) },
            ManjaStatus::INTERNAL
        );
        let mut length = 0;
        // SAFETY: callback panics inside the generated trampoline.
        assert_eq!(
            unsafe { document_length(api.host, 1, 1, &mut length) },
            ManjaStatus::INTERNAL
        );
        let mut buffer = [0_u8; 1];
        let mut written = 0;
        // SAFETY: callback panics inside the generated trampoline.
        assert_eq!(
            unsafe {
                document_read(
                    api.host,
                    1,
                    1,
                    0,
                    buffer.as_mut_ptr(),
                    buffer.len(),
                    &mut written,
                )
            },
            ManjaStatus::INTERNAL
        );
        // SAFETY: null context returns before dispatching to the handler.
        assert_eq!(
            unsafe {
                document_read(
                    ptr::null_mut(),
                    1,
                    1,
                    0,
                    buffer.as_mut_ptr(),
                    buffer.len(),
                    &mut written,
                )
            },
            ManjaStatus::INVALID_ARGUMENT
        );
    }
}

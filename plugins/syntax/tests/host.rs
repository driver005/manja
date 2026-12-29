#![allow(dead_code)]

use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::size_of;
use std::ptr;
use std::sync::Mutex;

use abi::{
    ManjaByteRange, ManjaEditDeltaV1, ManjaHighlightSinkV1, ManjaHostApiV1, ManjaLanguageCatalogV1,
    ManjaLanguageDescriptorV1, ManjaStatus, ManjaString, ManjaSyntaxServiceV1, PluginAbi,
};

use super::fixture::LanguageFixture;
use super::shared::MockShared;
use super::types::MockState;

pub(super) struct MockHost {
    pub(super) shared: Box<MockShared>,
}

pub(super) struct MockCatalog {
    pub(super) _languages: Vec<*const ManjaLanguageDescriptorV1>,
    pub(super) catalog: ManjaLanguageCatalogV1,
}

impl MockHost {
    pub(super) fn new(languages: Vec<LanguageFixture>) -> Self {
        let mut map = HashMap::new();
        for fixture in languages {
            map.insert(fixture.id.clone(), Box::new(fixture));
        }
        Self {
            shared: Box::new(MockShared {
                state: Mutex::new(MockState::new(map)),
            }),
        }
    }

    pub(super) fn api_full(&self) -> ManjaHostApiV1 {
        ManjaHostApiV1 {
            struct_size: size_of::<ManjaHostApiV1>() as u32,
            abi_major: PluginAbi::MAJOR,
            abi_minor: PluginAbi::MINOR,
            host: (&*self.shared as *const MockShared)
                .cast_mut()
                .cast::<c_void>(),
            log: Some(Self::log_cb),
            register_syntax_service: Some(Self::register_syntax_service_cb),
            document_length: Some(Self::document_length_cb),
            document_read: Some(Self::document_read_cb),
            register_document_service: None,
            register_language_service: None,
        }
    }

    pub(super) fn catalog(&self, language: &str) -> MockCatalog {
        let state = self.shared.lock_state();
        let languages: Vec<*const ManjaLanguageDescriptorV1> = state
            .languages
            .values()
            .map(|fixture| &fixture.descriptor as *const ManjaLanguageDescriptorV1)
            .collect();
        let primary = state
            .languages
            .get(language)
            .map_or(ptr::null(), |fixture| {
                &fixture.descriptor as *const ManjaLanguageDescriptorV1
            });
        let languages_pointer = if languages.is_empty() {
            ptr::null()
        } else {
            languages.as_ptr()
        };
        MockCatalog {
            _languages: languages,
            catalog: ManjaLanguageCatalogV1 {
                primary,
                languages: languages_pointer,
                language_count: state.languages.len(),
            },
        }
    }

    pub(super) fn set_document(&self, document: u64, version: u64, text: &str) {
        self.set_document_bytes(document, version, text.as_bytes());
    }

    pub(super) fn set_document_bytes(&self, document: u64, version: u64, bytes: &[u8]) {
        let mut state = self.shared.lock_state();
        state
            .documents
            .entry(document)
            .or_default()
            .insert(version, bytes.to_vec());
    }

    pub(super) fn registered_service(&self) -> Option<ManjaSyntaxServiceV1> {
        self.shared.lock_state().registered_service
    }

    pub(super) fn service(&self) -> ManjaSyntaxServiceV1 {
        self.registered_service()
            .expect("activation must register a syntax service")
    }

    pub(super) fn create_session(
        &self,
        service: &ManjaSyntaxServiceV1,
        language: &str,
        document: u64,
        version: u64,
    ) -> (i32, u64) {
        let catalog = self.catalog(language);
        self.create_session_with_catalog(service, &catalog.catalog, document, version)
    }

    pub(super) fn create_session_with_catalog(
        &self,
        service: &ManjaSyntaxServiceV1,
        catalog: &ManjaLanguageCatalogV1,
        document: u64,
        version: u64,
    ) -> (i32, u64) {
        let api = self.api_full();
        let mut session = 0u64;
        // SAFETY: all pointers reference live test values for this call.
        let status = unsafe {
            (service.create_session.expect("create_session callback"))(
                service.instance,
                &api,
                catalog,
                document,
                version,
                &mut session,
            )
        };
        (status, session)
    }

    pub(super) fn apply_edit(
        &self,
        service: &ManjaSyntaxServiceV1,
        session: u64,
        document: u64,
        delta: &ManjaEditDeltaV1,
    ) -> i32 {
        // SAFETY: all pointers reference live test values for this call.
        unsafe {
            (service.apply_edit.expect("apply_edit callback"))(
                service.instance,
                session,
                document,
                delta,
            )
        }
    }

    pub(super) fn highlight(
        &self,
        service: &ManjaSyntaxServiceV1,
        session: u64,
        document: u64,
        version: u64,
        range: ManjaByteRange,
        sink: &ManjaHighlightSinkV1,
    ) -> i32 {
        // SAFETY: all pointers reference live test values for this call.
        unsafe {
            (service.highlight.expect("highlight callback"))(
                service.instance,
                session,
                document,
                version,
                range,
                sink,
            )
        }
    }

    pub(super) fn destroy_session(&self, service: &ManjaSyntaxServiceV1, session: u64) {
        // SAFETY: the callback and instance come from a live registered vtable.
        unsafe {
            (service.destroy_session.expect("destroy_session callback"))(service.instance, session);
        }
    }

    pub(super) unsafe fn shared_from<'a>(host: *mut c_void) -> Option<&'a MockShared> {
        if host.is_null() {
            None
        } else {
            // SAFETY: MockHost passes a pointer to its live Box allocation.
            Some(unsafe { &*(host as *const MockShared) })
        }
    }

    pub(super) unsafe extern "C" fn log_cb(_host: *mut c_void, _level: i32, _message: ManjaString) {
    }

    pub(super) unsafe extern "C" fn register_syntax_service_cb(
        host: *mut c_void,
        service: *const ManjaSyntaxServiceV1,
    ) -> i32 {
        // SAFETY: host pointer comes from the mock API.
        let Some(shared) = (unsafe { Self::shared_from(host) }) else {
            return ManjaStatus::INVALID_ARGUMENT;
        };
        let mut state = shared.lock_state();
        if let Some(status) = state.register_service_status
            && status != ManjaStatus::OK
        {
            return status;
        }
        if service.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        // SAFETY: service points to the plugin's live vtable during activate.
        let copied = unsafe { *service };
        state.registered_service = Some(copied);
        state.register_service_status.unwrap_or(ManjaStatus::OK)
    }

    pub(super) unsafe extern "C" fn document_length_cb(
        host: *mut c_void,
        document: u64,
        version: u64,
        out_length: *mut u64,
    ) -> i32 {
        if out_length.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        // SAFETY: host pointer comes from the mock API.
        let Some(shared) = (unsafe { Self::shared_from(host) }) else {
            return ManjaStatus::INVALID_ARGUMENT;
        };
        let state = shared.lock_state();
        if let Some(status) = state.document_length_status {
            return status;
        }
        if let Some(length) = state.document_length_override {
            // SAFETY: out_length is non-null and writable.
            unsafe {
                out_length.write(length);
            }
            return ManjaStatus::OK;
        }
        match state
            .documents
            .get(&document)
            .and_then(|versions| versions.get(&version))
        {
            Some(bytes) => {
                // SAFETY: out_length is non-null and writable.
                unsafe {
                    out_length.write(bytes.len() as u64);
                }
                ManjaStatus::OK
            }
            None => ManjaStatus::NOT_FOUND,
        }
    }

    pub(super) unsafe extern "C" fn document_read_cb(
        host: *mut c_void,
        document: u64,
        version: u64,
        offset: u64,
        buffer: *mut u8,
        capacity: usize,
        out_written: *mut usize,
    ) -> i32 {
        if out_written.is_null() || (capacity > 0 && buffer.is_null()) {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        let Ok(start) = usize::try_from(offset) else {
            return ManjaStatus::INVALID_ARGUMENT;
        };
        // SAFETY: host pointer comes from the mock API.
        let Some(shared) = (unsafe { Self::shared_from(host) }) else {
            return ManjaStatus::INVALID_ARGUMENT;
        };
        let state = shared.lock_state();
        if let Some(status) = state.document_read_status {
            return status;
        }
        if state.document_read_zero {
            // SAFETY: out_written is non-null and writable.
            unsafe {
                out_written.write(0);
            }
            return ManjaStatus::OK;
        }
        let Some(bytes) = state
            .documents
            .get(&document)
            .and_then(|versions| versions.get(&version))
        else {
            return ManjaStatus::NOT_FOUND;
        };
        if start > bytes.len() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        let mut count = (bytes.len() - start).min(capacity);
        if let Some(chunk) = state.document_read_chunk {
            count = count.min(chunk);
        }
        if count > 0 {
            // SAFETY: buffer has capacity bytes and bytes slice has count bytes.
            unsafe {
                ptr::copy_nonoverlapping(bytes[start..].as_ptr(), buffer, count);
            }
        }
        // SAFETY: out_written is non-null and writable.
        unsafe {
            out_written.write(count);
        }
        ManjaStatus::OK
    }
}

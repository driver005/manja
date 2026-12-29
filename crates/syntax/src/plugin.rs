use std::collections::HashMap;
use std::ffi::{c_char, c_void};
use std::mem::size_of;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use abi::{
    ManjaByteRange, ManjaEditDeltaV1, ManjaHighlightSinkV1, ManjaHighlightSpanV1, ManjaHostApiV1,
    ManjaPluginDescriptorV1, ManjaStatus, ManjaString, ManjaSyntaxSession, PluginAbi,
    SyntaxServiceGlue, SyntaxServiceHandler,
};

use crate::edit::ByteEdit;
use crate::host::{HostBinding, HostRuntimeResolver, HostText};
use crate::runtime::{LanguageRuntime, RuntimeResolver};
use crate::session::SyntaxSession;
use crate::text::TextSnapshot;

/// Static metadata and lifecycle entry points for the `syntax.tree-sitter`
/// plugin.
pub struct SyntaxPlugin;

impl SyntaxPlugin {
    /// Stable plugin identifier exported in the plugin descriptor.
    pub const ID: &'static str = "syntax.tree-sitter";

    const fn static_string(value: &'static str) -> ManjaString {
        ManjaString {
            data: value.as_ptr().cast::<c_char>(),
            len: value.len(),
        }
    }

    /// Returns the static plugin descriptor used by the exported C ABI symbol.
    #[must_use]
    pub fn descriptor() -> &'static ManjaPluginDescriptorV1 {
        &DESCRIPTOR.0
    }

    /// Validates the host API table, stores it, and registers the syntax
    /// service vtable with the host.
    unsafe extern "C" fn activate(host: *const ManjaHostApiV1) -> i32 {
        Self::guard(|| {
            // SAFETY: `host` is the host-owned API table checked by
            // `HostBinding::from_raw`.
            let binding = match unsafe { HostBinding::from_raw(host) } {
                Ok(binding) => binding,
                Err(status) => return status,
            };
            if !binding.can_register_syntax_service() {
                return ManjaStatus::INVALID_ARGUMENT;
            }
            let core = PluginCore::global();
            {
                let mut state = core.lock_state();
                if state.active_host.is_some() {
                    return ManjaStatus::ALREADY_EXISTS;
                }
                state.active_host = Some(binding);
                state.sessions.clear();
            }
            let instance = (core as *const PluginCore).cast_mut().cast::<c_void>();
            // SAFETY: `PluginCore::global` returns a static value that stays
            // live and aligned for the process lifetime; handler methods use
            // interior mutability and `PluginCore` is `Sync`.
            let service = unsafe { SyntaxServiceGlue::<PluginCore>::build(instance) };
            let status = binding.register_syntax_service(&service);
            if status != ManjaStatus::OK {
                let mut state = core.lock_state();
                state.active_host = None;
                state.sessions.clear();
                return status;
            }
            ManjaStatus::OK
        })
    }

    /// Clears all active sessions and drops the stored host binding.
    unsafe extern "C" fn deactivate() -> i32 {
        Self::guard(|| {
            let core = PluginCore::global();
            let mut state = core.lock_state();
            state.sessions.clear();
            state.active_host = None;
            ManjaStatus::OK
        })
    }

    fn guard<F: FnOnce() -> i32>(body: F) -> i32 {
        match catch_unwind(AssertUnwindSafe(body)) {
            Ok(status) => status,
            Err(_) => ManjaStatus::INTERNAL,
        }
    }
}

const PLUGIN_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Wrapper making the immutable descriptor shareable as a static.
#[repr(transparent)]
struct PluginDescriptorStorage(ManjaPluginDescriptorV1);

// SAFETY: the descriptor is immutable for the process lifetime and contains
// only static string pointers and C function pointers.
unsafe impl Sync for PluginDescriptorStorage {}

static DESCRIPTOR: PluginDescriptorStorage = PluginDescriptorStorage(ManjaPluginDescriptorV1 {
    struct_size: size_of::<ManjaPluginDescriptorV1>() as u32,
    abi_major: PluginAbi::MAJOR,
    abi_minor: PluginAbi::MINOR,
    plugin_id: SyntaxPlugin::static_string(SyntaxPlugin::ID),
    version: SyntaxPlugin::static_string(PLUGIN_VERSION),
    activate: Some(SyntaxPlugin::activate),
    deactivate: Some(SyntaxPlugin::deactivate),
});

/// Process-global plugin state shared by all service vtables.
struct PluginCore {
    state: Mutex<CoreState>,
}

struct CoreState {
    active_host: Option<HostBinding>,
    sessions: HashMap<u64, Arc<Mutex<FfiSession>>>,
    next_session: u64,
}

impl PluginCore {
    fn global() -> &'static PluginCore {
        static CORE: OnceLock<PluginCore> = OnceLock::new();
        CORE.get_or_init(|| PluginCore {
            state: Mutex::new(CoreState {
                active_host: None,
                sessions: HashMap::new(),
                next_session: 1,
            }),
        })
    }

    fn lock_state(&self) -> MutexGuard<'_, CoreState> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn active_host(&self) -> Option<HostBinding> {
        self.lock_state().active_host
    }
}

/// One FFI syntax session: engine state plus host binding and document
/// identity.
struct FfiSession {
    session: SyntaxSession,
    host: HostBinding,
    document: u64,
    dirty: bool,
}

impl FfiSession {
    /// Marks the session dirty after a fallback edit and records the target
    /// version/length so the next highlight reparses from the host document.
    fn mark_dirty(&mut self, version: u64, expected_new_len: usize) -> i32 {
        self.session.mark_dirty(version, expected_new_len);
        self.dirty = true;
        ManjaStatus::OK
    }

    fn lock(handle: &Arc<Mutex<Self>>) -> MutexGuard<'_, Self> {
        handle
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl PluginCore {
    fn is_service_instance(&self) -> bool {
        std::ptr::eq(self, Self::global())
    }
}

impl SyntaxServiceHandler for PluginCore {
    fn create_session(
        &self,
        host: *const ManjaHostApiV1,
        language_id: ManjaString,
        document: u64,
        version: u64,
        out_session: *mut ManjaSyntaxSession,
    ) -> i32 {
        if out_session.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        // SAFETY: checked non-null above.
        unsafe {
            std::ptr::write(out_session, 0);
        }
        if !self.is_service_instance() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        if self.active_host().is_none() {
            return ManjaStatus::INVALID_STATE;
        }
        // SAFETY: `host` is validated by `HostBinding::from_raw`.
        let binding = match unsafe { HostBinding::from_raw(host) } {
            Ok(binding) => binding,
            Err(status) => return status,
        };
        let Some(language) = language_id.to_str().filter(|id| !id.is_empty()) else {
            return ManjaStatus::INVALID_ARGUMENT;
        };
        let pointer = match binding.find_language(language) {
            Ok(pointer) => pointer,
            Err(status) => return status,
        };
        let runtime = match LanguageRuntime::from_descriptor_ptr(pointer) {
            Ok(runtime) => Arc::new(runtime),
            Err(error) => return error.status_code(),
        };
        let resolver: Arc<dyn RuntimeResolver> = Arc::new(HostRuntimeResolver::new(binding));
        let text = match HostText::new(binding, document, version) {
            Ok(text) => text,
            Err(status) => return status,
        };
        let session = match SyntaxSession::from_runtime(runtime, resolver, version, &text) {
            Ok(session) => session,
            Err(error) => return error.status_code(),
        };
        let status = text.error_status();
        if status != ManjaStatus::OK {
            return status;
        }
        let ffi = FfiSession {
            session,
            host: binding,
            document,
            dirty: false,
        };
        let id = {
            let mut state = self.lock_state();
            if state.active_host.is_none() {
                return ManjaStatus::INVALID_STATE;
            }
            let mut id = state.next_session.max(1);
            loop {
                if id == 0 {
                    id = 1;
                }
                if !state.sessions.contains_key(&id) {
                    break;
                }
                id = id.wrapping_add(1);
            }
            state.next_session = id.wrapping_add(1);
            state.sessions.insert(id, Arc::new(Mutex::new(ffi)));
            id
        };
        // SAFETY: checked non-null above.
        unsafe {
            std::ptr::write(out_session, id);
        }
        ManjaStatus::OK
    }

    fn apply_edit(
        &self,
        session: ManjaSyntaxSession,
        document: u64,
        delta: *const ManjaEditDeltaV1,
    ) -> i32 {
        if !self.is_service_instance() || delta.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        if self.active_host().is_none() {
            return ManjaStatus::INVALID_STATE;
        }
        // SAFETY: checked non-null above; `ManjaEditDeltaV1` is a plain C
        // struct without a size header.
        let delta = unsafe { *delta };
        let session_arc = {
            let state = self.lock_state();
            match state.sessions.get(&session).cloned() {
                Some(session) => session,
                None => return ManjaStatus::NOT_FOUND,
            }
        };
        let mut guard = FfiSession::lock(&session_arc);
        let ffi = &mut *guard;
        if document != ffi.document {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        let current_version = ffi.session.version();
        if delta.version <= current_version {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        let old_len = ffi.session.text_len();
        let start = match usize::try_from(delta.start_byte) {
            Ok(value) => value,
            Err(_) => return ManjaStatus::INVALID_ARGUMENT,
        };
        let old_end = match usize::try_from(delta.old_end_byte) {
            Ok(value) => value,
            Err(_) => return ManjaStatus::INVALID_ARGUMENT,
        };
        let new_end = match usize::try_from(delta.new_end_byte) {
            Ok(value) => value,
            Err(_) => return ManjaStatus::INVALID_ARGUMENT,
        };
        if start > old_end || old_end > old_len || new_end < start {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        let removed = old_end - start;
        let inserted = new_end - start;
        let expected_new_len = match old_len
            .checked_sub(removed)
            .and_then(|value| value.checked_add(inserted))
        {
            Some(value) => value,
            None => return ManjaStatus::INVALID_ARGUMENT,
        };
        let new_len = match ffi.host.document_length(document, delta.version) {
            Ok(length) => match usize::try_from(length) {
                Ok(length) => length,
                Err(_) => return ManjaStatus::LIMIT,
            },
            Err(_) => return ffi.mark_dirty(delta.version, expected_new_len),
        };
        if new_len != expected_new_len {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        let old_text = match HostText::new(ffi.host, document, current_version) {
            Ok(text) => text,
            Err(_) => return ffi.mark_dirty(delta.version, new_len),
        };
        if old_text.len() != old_len {
            return ffi.mark_dirty(delta.version, new_len);
        }
        let new_text = match HostText::new(ffi.host, document, delta.version) {
            Ok(text) => text,
            Err(_) => return ffi.mark_dirty(delta.version, new_len),
        };
        if new_text.len() != new_len {
            return ffi.mark_dirty(delta.version, new_len);
        }
        let byte_edit = ByteEdit::new(start, old_end, new_end);
        let edit_result = crate::edit::TextEdit::from_byte_edit(byte_edit, &old_text, &new_text);
        let host_status = if old_text.error_status() != ManjaStatus::OK {
            old_text.error_status()
        } else {
            new_text.error_status()
        };
        if host_status != ManjaStatus::OK {
            return ffi.mark_dirty(delta.version, new_len);
        }
        let edit = match edit_result {
            Ok(edit) => edit,
            Err(error) => return error.status_code(),
        };
        match ffi.session.apply_edit(delta.version, &edit, &new_text) {
            Ok(()) => {
                let status = new_text.error_status();
                if status != ManjaStatus::OK {
                    return ffi.mark_dirty(delta.version, new_len);
                }
                ffi.dirty = false;
                ManjaStatus::OK
            }
            Err(error) => {
                let status = new_text.error_status();
                if status != ManjaStatus::OK {
                    return ffi.mark_dirty(delta.version, new_len);
                }
                error.status_code()
            }
        }
    }

    fn highlight(
        &self,
        session: ManjaSyntaxSession,
        document: u64,
        version: u64,
        range: ManjaByteRange,
        sink: *const ManjaHighlightSinkV1,
    ) -> i32 {
        if !self.is_service_instance() || sink.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        // SAFETY: `sink` is non-null and the host guarantees a readable struct.
        let sink_struct_size = unsafe { std::ptr::addr_of!((*sink).struct_size).read() };
        if sink_struct_size < size_of::<ManjaHighlightSinkV1>() as u32 {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        // SAFETY: `sink_struct_size` covers the V1 layout.
        let sink = unsafe { *sink };
        let Some(emit) = sink.emit else {
            return ManjaStatus::INVALID_ARGUMENT;
        };
        let start = match usize::try_from(range.start) {
            Ok(value) => value,
            Err(_) => return ManjaStatus::INVALID_ARGUMENT,
        };
        let end = match usize::try_from(range.end) {
            Ok(value) => value,
            Err(_) => return ManjaStatus::INVALID_ARGUMENT,
        };
        if start > end {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        if self.active_host().is_none() {
            return ManjaStatus::INVALID_STATE;
        }
        let session_arc = {
            let state = self.lock_state();
            match state.sessions.get(&session).cloned() {
                Some(session) => session,
                None => return ManjaStatus::NOT_FOUND,
            }
        };
        let mut guard = FfiSession::lock(&session_arc);
        let ffi = &mut *guard;
        if document != ffi.document {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        let current_version = ffi.session.version();
        if version < current_version {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        if ffi.dirty || version != current_version {
            let text = match HostText::new(ffi.host, document, version) {
                Ok(text) => text,
                Err(status) => return status,
            };
            if let Err(error) = ffi.session.reparse_document(version, &text) {
                let status = text.error_status();
                ffi.dirty = true;
                return if status != ManjaStatus::OK {
                    status
                } else {
                    error.status_code()
                };
            }
            let status = text.error_status();
            if status != ManjaStatus::OK {
                ffi.dirty = true;
                return status;
            }
            ffi.dirty = false;
        }
        let text = match HostText::new(ffi.host, document, version) {
            Ok(text) => text,
            Err(status) => return status,
        };
        if text.len() != ffi.session.text_len() {
            if let Err(error) = ffi.session.reparse_document(version, &text) {
                let status = text.error_status();
                ffi.dirty = true;
                return if status != ManjaStatus::OK {
                    status
                } else {
                    error.status_code()
                };
            }
            let status = text.error_status();
            if status != ManjaStatus::OK {
                ffi.dirty = true;
                return status;
            }
            ffi.dirty = false;
        }
        let byte_range = start..end;
        if let Err(error) = crate::text::TextSnapshotExt::validate_range(&text, &byte_range) {
            let status = text.error_status();
            return if status != ManjaStatus::OK {
                status
            } else {
                error.status_code()
            };
        }
        let highlights = match ffi.session.highlights_in(&text, byte_range) {
            Ok(highlights) => highlights,
            Err(error) => {
                let status = text.error_status();
                return if status != ManjaStatus::OK {
                    status
                } else {
                    error.status_code()
                };
            }
        };
        let status = text.error_status();
        if status != ManjaStatus::OK {
            return status;
        }
        let names: Vec<ManjaString> = highlights
            .names()
            .iter()
            .map(|name| ManjaString::from_text(name))
            .collect();
        let spans: Vec<ManjaHighlightSpanV1> = highlights
            .spans()
            .iter()
            .map(|span| ManjaHighlightSpanV1 {
                start_byte: span.start_byte as u64,
                end_byte: span.end_byte as u64,
                highlight_id: span.highlight.0,
                flags: 0,
            })
            .collect();
        drop(guard);
        // SAFETY: the callback, data pointers, and spans/names arrays remain
        // valid for the duration of the call as required by the sink contract.
        let emit_status = unsafe {
            emit(
                sink.user_data,
                spans.as_ptr(),
                spans.len(),
                names.as_ptr(),
                names.len(),
            )
        };
        if emit_status == ManjaStatus::OK {
            ManjaStatus::OK
        } else {
            HostBinding::normalize_status(emit_status)
        }
    }

    fn destroy_session(&self, session: ManjaSyntaxSession) {
        if !self.is_service_instance() {
            return;
        }
        let mut state = self.lock_state();
        state.sessions.remove(&session);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn non_global_handler_instance_is_rejected_without_ub() {
        let mut foreign = PluginCore {
            state: Mutex::new(CoreState {
                active_host: None,
                sessions: HashMap::new(),
                next_session: 1,
            }),
        };
        let instance = (&mut foreign as *mut PluginCore).cast::<c_void>();
        // SAFETY: `foreign` is live, aligned, and not moved for this test.
        let service = unsafe { SyntaxServiceGlue::<PluginCore>::build(instance) };
        let mut session = 99u64;
        // SAFETY: `service.instance` points to the live `foreign` core above.
        let status = unsafe {
            (service.create_session.expect("create_session callback"))(
                service.instance,
                std::ptr::null(),
                ManjaString::empty(),
                1,
                1,
                &mut session,
            )
        };
        assert_eq!(status, ManjaStatus::INVALID_ARGUMENT);
        assert_eq!(session, 0);
        let delta = ManjaEditDeltaV1 {
            version: 2,
            start_byte: 0,
            old_end_byte: 0,
            new_end_byte: 0,
        };
        // SAFETY: `service.instance` points to the live `foreign` core above.
        let status = unsafe {
            (service.apply_edit.expect("apply_edit callback"))(service.instance, 1, 1, &delta)
        };
        assert_eq!(status, ManjaStatus::INVALID_ARGUMENT);
        let sink = ManjaHighlightSinkV1 {
            struct_size: size_of::<ManjaHighlightSinkV1>() as u32,
            user_data: std::ptr::null_mut(),
            emit: None,
        };
        // SAFETY: `service.instance` points to the live `foreign` core above.
        let status = unsafe {
            (service.highlight.expect("highlight callback"))(
                service.instance,
                1,
                1,
                1,
                ManjaByteRange::new(0, 1),
                &sink,
            )
        };
        assert_eq!(status, ManjaStatus::INVALID_ARGUMENT);
        // SAFETY: `service.instance` points to the live `foreign` core above.
        unsafe {
            (service.destroy_session.expect("destroy_session callback"))(service.instance, 1);
        }
        assert!(
            foreign
                .state
                .lock()
                .expect("state lock")
                .sessions
                .is_empty()
        );
    }
}

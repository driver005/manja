use super::*;

/// Process-global plugin state shared by all service vtables.
pub(super) struct PluginCore {
    pub(super) state: Mutex<CoreState>,
}

impl PluginCore {
    pub(super) fn new() -> Self {
        Self {
            state: Mutex::new(CoreState::new()),
        }
    }

    pub(super) fn global() -> &'static PluginCore {
        static CORE: OnceLock<PluginCore> = OnceLock::new();
        CORE.get_or_init(Self::new)
    }

    #[allow(dead_code)]
    pub(super) fn destroy(self) {
        let Self { state } = self;
        let state = match state.into_inner() {
            Ok(state) => state,
            Err(poisoned) => poisoned.into_inner(),
        };
        state.destroy();
    }

    pub(super) fn lock_state(&self) -> MutexGuard<'_, CoreState> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(super) fn active_host(&self) -> Option<HostBinding> {
        self.lock_state().active_host
    }
}

impl PluginCore {
    pub(super) fn is_service_instance(&self) -> bool {
        std::ptr::eq(self, Self::global())
    }
}

impl SyntaxServiceHandler for PluginCore {
    fn create_session(
        &self,
        host: *const ManjaHostApiV1,
        catalog: *const ManjaLanguageCatalogV1,
        document: u64,
        version: u64,
        out_session: *mut ManjaSession,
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
        if catalog.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        // SAFETY: checked non-null and the host supplies a readable catalog for
        // the duration of this call; the struct is copied before returning.
        let catalog = unsafe { *catalog };
        if catalog.primary.is_null() {
            return ManjaStatus::NOT_FOUND;
        }
        if catalog.language_count > 0 && catalog.languages.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        let runtime = match LanguageRuntime::from_descriptor_ptr(catalog.primary) {
            Ok(runtime) => Arc::new(runtime),
            Err(error) => return error.status_code(),
        };
        // SAFETY: the catalog list pointer/count were validated above and the
        // host contract guarantees the listed pointers remain valid for reads.
        let resolver: Arc<dyn RuntimeResolver> =
            Arc::new(unsafe { HostRuntimeResolver::from_catalog(&catalog) });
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
        let ffi = FfiSession::new(session, binding, document);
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
        session: ManjaSession,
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
        session: ManjaSession,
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

    fn destroy_session(&self, session: ManjaSession) {
        if !self.is_service_instance() {
            return;
        }
        let mut state = self.lock_state();
        state.sessions.remove(&session);
    }
}

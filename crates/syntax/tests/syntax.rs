use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::size_of;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard};

use abi::{
    ManjaByteRange, ManjaEditDeltaV1, ManjaHighlightSinkV1, ManjaHighlightSpanV1, ManjaHostApiV1,
    ManjaLanguageDescriptorV1, ManjaPluginDescriptorV1, ManjaStatus, ManjaString,
    ManjaSyntaxServiceV1, ManjaSyntaxSession, PluginAbi, SyntaxServiceGlue, SyntaxServiceHandler,
};
use syntax::{
    ByteEdit, SnapshotOptions, SyntaxPlugin, SyntaxSession, TextSnapshot,
    manja_plugin_descriptor_v1,
};

static FFI_LOCK: Mutex<()> = Mutex::new(());

struct LanguageFixture {
    descriptor: ManjaLanguageDescriptorV1,
    id: String,
    _display_name: String,
    _highlights: String,
    _injections: String,
    _locals: String,
    _tags: String,
}

impl LanguageFixture {
    #[allow(clippy::too_many_arguments)]
    fn new(
        id: &str,
        highlights: &str,
        injections: &str,
        locals: &str,
        tags: &str,
        grammar: Option<unsafe extern "C" fn() -> *const c_void>,
    ) -> Self {
        let id = id.to_owned();
        let display_name = id.clone();
        let highlights = highlights.to_owned();
        let injections = injections.to_owned();
        let locals = locals.to_owned();
        let tags = tags.to_owned();
        let mut descriptor = ManjaLanguageDescriptorV1::empty();
        descriptor.id = ManjaString::from_text(&id);
        descriptor.display_name = ManjaString::from_text(&display_name);
        descriptor.highlights_query = ManjaString::from_text(&highlights);
        descriptor.injections_query = ManjaString::from_text(&injections);
        descriptor.locals_query = ManjaString::from_text(&locals);
        descriptor.tags_query = ManjaString::from_text(&tags);
        descriptor.grammar_abi_version = PluginAbi::GRAMMAR_ABI_VERSION;
        descriptor.get_grammar = grammar;
        Self {
            descriptor,
            id,
            _display_name: display_name,
            _highlights: highlights,
            _injections: injections,
            _locals: locals,
            _tags: tags,
        }
    }

    fn rust() -> Self {
        Self::new(
            "rust",
            tree_sitter_rust::HIGHLIGHTS_QUERY,
            tree_sitter_rust::INJECTIONS_QUERY,
            "",
            tree_sitter_rust::TAGS_QUERY,
            Some(MockHost::rust_grammar),
        )
    }

    fn json() -> Self {
        Self::new(
            "json",
            tree_sitter_json::HIGHLIGHTS_QUERY,
            "",
            "",
            "",
            Some(MockHost::json_grammar),
        )
    }

    fn markdown() -> Self {
        Self::new(
            "markdown",
            tree_sitter_md::HIGHLIGHT_QUERY_BLOCK,
            tree_sitter_md::INJECTION_QUERY_BLOCK,
            "",
            "",
            Some(MockHost::markdown_grammar),
        )
    }

    fn with_grammar_abi(mut self, abi: u32) -> Self {
        self.descriptor.grammar_abi_version = abi;
        self
    }

    fn with_struct_size(mut self, size: u32) -> Self {
        self.descriptor.struct_size = size;
        self
    }

    fn with_descriptor_abi_major(mut self, major: u32) -> Self {
        self.descriptor.abi_major = major;
        self
    }
}

struct MockState {
    languages: HashMap<String, Box<LanguageFixture>>,
    documents: HashMap<u64, HashMap<u64, Vec<u8>>>,
    registered_service: Option<ManjaSyntaxServiceV1>,
}

struct MockShared {
    state: Mutex<MockState>,
}

impl MockShared {
    fn lock_state(&self) -> MutexGuard<'_, MockState> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

struct MockHost {
    shared: Box<MockShared>,
}

impl MockHost {
    fn new(languages: Vec<LanguageFixture>) -> Self {
        let mut map = HashMap::new();
        for fixture in languages {
            map.insert(fixture.id.clone(), Box::new(fixture));
        }
        Self {
            shared: Box::new(MockShared {
                state: Mutex::new(MockState {
                    languages: map,
                    documents: HashMap::new(),
                    registered_service: None,
                }),
            }),
        }
    }

    fn api_full(&self) -> ManjaHostApiV1 {
        ManjaHostApiV1 {
            struct_size: size_of::<ManjaHostApiV1>() as u32,
            abi_major: PluginAbi::MAJOR,
            abi_minor: PluginAbi::MINOR,
            host: (&*self.shared as *const MockShared)
                .cast_mut()
                .cast::<c_void>(),
            log: Some(Self::log_cb),
            register_language: Some(Self::register_language_cb),
            register_syntax_service: Some(Self::register_syntax_service_cb),
            find_language: Some(Self::find_language_cb),
            document_length: Some(Self::document_length_cb),
            document_read: Some(Self::document_read_cb),
        }
    }

    fn set_document(&self, document: u64, version: u64, text: &str) {
        let mut state = self.shared.lock_state();
        state
            .documents
            .entry(document)
            .or_default()
            .insert(version, text.as_bytes().to_vec());
    }

    fn registered_service(&self) -> Option<ManjaSyntaxServiceV1> {
        self.shared.lock_state().registered_service
    }

    fn service(&self) -> ManjaSyntaxServiceV1 {
        self.registered_service()
            .expect("activation must register a syntax service")
    }

    fn create_session(
        &self,
        service: &ManjaSyntaxServiceV1,
        language: &str,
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
                ManjaString::from_text(language),
                document,
                version,
                &mut session,
            )
        };
        (status, session)
    }

    fn apply_edit(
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

    fn highlight(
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

    fn destroy_session(&self, service: &ManjaSyntaxServiceV1, session: u64) {
        // SAFETY: the callback and instance come from a live registered vtable.
        unsafe {
            (service.destroy_session.expect("destroy_session callback"))(service.instance, session);
        }
    }

    unsafe fn shared_from<'a>(host: *mut c_void) -> Option<&'a MockShared> {
        if host.is_null() {
            None
        } else {
            // SAFETY: MockHost passes a pointer to its live Arc allocation.
            Some(unsafe { &*(host as *const MockShared) })
        }
    }

    unsafe extern "C" fn log_cb(_host: *mut c_void, _level: i32, _message: ManjaString) {}

    unsafe extern "C" fn register_language_cb(
        _host: *mut c_void,
        _language: *const ManjaLanguageDescriptorV1,
    ) -> i32 {
        ManjaStatus::OK
    }

    unsafe extern "C" fn register_syntax_service_cb(
        host: *mut c_void,
        service: *const ManjaSyntaxServiceV1,
    ) -> i32 {
        if service.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        // SAFETY: checked non-null above; host pointer comes from the mock API.
        let Some(shared) = (unsafe { Self::shared_from(host) }) else {
            return ManjaStatus::INVALID_ARGUMENT;
        };
        // SAFETY: service points to the plugin's live vtable during activate.
        let copied = unsafe { *service };
        shared.lock_state().registered_service = Some(copied);
        ManjaStatus::OK
    }

    unsafe extern "C" fn find_language_cb(
        host: *mut c_void,
        language_id: ManjaString,
        out_language: *mut *const ManjaLanguageDescriptorV1,
    ) -> i32 {
        if out_language.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        let Some(id) = language_id.to_str() else {
            return ManjaStatus::INVALID_ARGUMENT;
        };
        // SAFETY: host pointer comes from the mock API.
        let Some(shared) = (unsafe { Self::shared_from(host) }) else {
            return ManjaStatus::INVALID_ARGUMENT;
        };
        let state = shared.lock_state();
        match state.languages.get(id) {
            Some(fixture) => {
                // SAFETY: out_language is non-null and writable.
                unsafe {
                    out_language.write(&fixture.descriptor as *const ManjaLanguageDescriptorV1);
                }
                ManjaStatus::OK
            }
            None => {
                // SAFETY: out_language is non-null and writable.
                unsafe {
                    out_language.write(ptr::null());
                }
                ManjaStatus::NOT_FOUND
            }
        }
    }

    unsafe extern "C" fn document_length_cb(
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

    unsafe extern "C" fn document_read_cb(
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
        let count = (bytes.len() - start).min(capacity);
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

    unsafe extern "C" fn rust_grammar() -> *const c_void {
        let grammar = tree_sitter_rust::LANGUAGE.into_raw();
        // SAFETY: official grammar function returns a static language pointer.
        unsafe { grammar() }.cast::<c_void>()
    }

    unsafe extern "C" fn json_grammar() -> *const c_void {
        let grammar = tree_sitter_json::LANGUAGE.into_raw();
        // SAFETY: official grammar function returns a static language pointer.
        unsafe { grammar() }.cast::<c_void>()
    }

    unsafe extern "C" fn markdown_grammar() -> *const c_void {
        let grammar = tree_sitter_md::LANGUAGE.into_raw();
        // SAFETY: official grammar function returns a static language pointer.
        unsafe { grammar() }.cast::<c_void>()
    }
}

struct ActiveGuard<'a> {
    _lock: MutexGuard<'a, ()>,
}

impl ActiveGuard<'static> {
    fn acquire(host: &MockHost) -> Self {
        let lock = FFI_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let api = host.api_full();
        // SAFETY: the mock host API is valid for the duration of the call.
        let status = unsafe {
            (SyntaxPlugin::descriptor()
                .activate
                .expect("activate callback"))(&api)
        };
        assert_eq!(status, ManjaStatus::OK, "plugin activation failed");
        Self { _lock: lock }
    }
}

impl Drop for ActiveGuard<'_> {
    fn drop(&mut self) {
        // SAFETY: deactivate has no pointer arguments.
        let status = unsafe {
            (SyntaxPlugin::descriptor()
                .deactivate
                .expect("deactivate callback"))()
        };
        assert_eq!(status, ManjaStatus::OK);
    }
}

#[derive(Default)]
struct SinkState {
    spans: Vec<ManjaHighlightSpanV1>,
    names: Vec<String>,
    emit_calls: usize,
}

impl SinkState {
    fn vtable(&mut self) -> ManjaHighlightSinkV1 {
        ManjaHighlightSinkV1 {
            struct_size: size_of::<ManjaHighlightSinkV1>() as u32,
            user_data: (self as *mut SinkState).cast::<c_void>(),
            emit: Some(Self::emit_cb),
        }
    }

    unsafe extern "C" fn emit_cb(
        user_data: *mut c_void,
        spans: *const ManjaHighlightSpanV1,
        span_count: usize,
        names: *const ManjaString,
        name_count: usize,
    ) -> i32 {
        if user_data.is_null()
            || (span_count > 0 && spans.is_null())
            || (name_count > 0 && names.is_null())
        {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        // SAFETY: user_data points to the live SinkState in the test.
        let state = unsafe { &mut *(user_data as *mut SinkState) };
        state.emit_calls += 1;
        // SAFETY: pointers are non-null when counts are non-zero and valid for
        // the duration of the emit call.
        let span_slice = if span_count == 0 {
            &[][..]
        } else {
            unsafe { std::slice::from_raw_parts(spans, span_count) }
        };
        // SAFETY: see above.
        let name_slice = if name_count == 0 {
            &[][..]
        } else {
            unsafe { std::slice::from_raw_parts(names, name_count) }
        };
        state.spans = span_slice.to_vec();
        state.names = name_slice
            .iter()
            .map(|name| name.to_str().unwrap_or("<invalid>").to_owned())
            .collect();
        ManjaStatus::OK
    }

    fn has_span_named(&self, name: &str) -> bool {
        self.spans.iter().any(|span| {
            self.names
                .get(span.highlight_id as usize)
                .is_some_and(|capture| capture == name || capture.starts_with(&format!("{name}.")))
        })
    }

    fn has_name_containing(&self, fragment: &str) -> bool {
        self.names.iter().any(|name| name.contains(fragment))
    }
}

struct GlueTestHandler {
    create_calls: AtomicUsize,
    apply_calls: AtomicUsize,
    highlight_calls: AtomicUsize,
    destroy_calls: AtomicUsize,
    panic_create: AtomicBool,
    panic_apply: AtomicBool,
    panic_highlight: AtomicBool,
    panic_destroy: AtomicBool,
}

impl GlueTestHandler {
    fn new() -> Self {
        Self {
            create_calls: AtomicUsize::new(0),
            apply_calls: AtomicUsize::new(0),
            highlight_calls: AtomicUsize::new(0),
            destroy_calls: AtomicUsize::new(0),
            panic_create: AtomicBool::new(false),
            panic_apply: AtomicBool::new(false),
            panic_highlight: AtomicBool::new(false),
            panic_destroy: AtomicBool::new(false),
        }
    }

    fn handler_pointer(&mut self) -> *mut Self {
        self as *mut Self
    }
}

impl SyntaxServiceHandler for GlueTestHandler {
    fn create_session(
        &self,
        _host: *const ManjaHostApiV1,
        _language_id: ManjaString,
        _document: u64,
        _version: u64,
        out_session: *mut ManjaSyntaxSession,
    ) -> i32 {
        self.create_calls.fetch_add(1, Ordering::SeqCst);
        if self.panic_create.load(Ordering::SeqCst) {
            panic!("test create_session panic");
        }
        if out_session.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        // SAFETY: out_session is non-null and writable for this callback.
        unsafe { out_session.write(7) };
        ManjaStatus::OK
    }

    fn apply_edit(
        &self,
        _session: ManjaSyntaxSession,
        _document: u64,
        _delta: *const ManjaEditDeltaV1,
    ) -> i32 {
        self.apply_calls.fetch_add(1, Ordering::SeqCst);
        if self.panic_apply.load(Ordering::SeqCst) {
            panic!("test apply_edit panic");
        }
        ManjaStatus::OK
    }

    fn highlight(
        &self,
        _session: ManjaSyntaxSession,
        _document: u64,
        _version: u64,
        _range: ManjaByteRange,
        _sink: *const ManjaHighlightSinkV1,
    ) -> i32 {
        self.highlight_calls.fetch_add(1, Ordering::SeqCst);
        if self.panic_highlight.load(Ordering::SeqCst) {
            panic!("test highlight panic");
        }
        ManjaStatus::OK
    }

    fn destroy_session(&self, _session: ManjaSyntaxSession) {
        self.destroy_calls.fetch_add(1, Ordering::SeqCst);
        if self.panic_destroy.load(Ordering::SeqCst) {
            panic!("test destroy_session panic");
        }
    }
}

#[test]
fn generated_service_glue_dispatches_and_contains_test_handler_panics() {
    let host = ManjaHostApiV1 {
        struct_size: size_of::<ManjaHostApiV1>() as u32,
        abi_major: PluginAbi::MAJOR,
        abi_minor: PluginAbi::MINOR,
        host: ptr::null_mut(),
        log: None,
        register_language: None,
        register_syntax_service: None,
        find_language: None,
        document_length: None,
        document_read: None,
    };
    let mut handler = GlueTestHandler::new();
    // SAFETY: handler lives for the duration of the test and is not moved.
    let service =
        unsafe { SyntaxServiceGlue::<GlueTestHandler>::with_handler(handler.handler_pointer()) };
    assert_eq!(
        service.struct_size as usize,
        size_of::<ManjaSyntaxServiceV1>()
    );
    assert_eq!(service.abi_major, PluginAbi::MAJOR);
    assert_eq!(service.abi_minor, PluginAbi::MINOR);

    let create = service.create_session.expect("create_session callback");
    let mut session = 0;
    // SAFETY: all pointers reference live test values for this call.
    let status = unsafe {
        create(
            service.instance,
            &host,
            ManjaString::from_text("test"),
            1,
            1,
            &mut session,
        )
    };
    assert_eq!(status, ManjaStatus::OK);
    assert_eq!(session, 7);

    let delta = ManjaEditDeltaV1 {
        version: 2,
        start_byte: 0,
        old_end_byte: 0,
        new_end_byte: 0,
    };
    // SAFETY: service instance is live and delta is borrowed for this call.
    assert_eq!(
        unsafe {
            (service.apply_edit.expect("apply_edit callback"))(service.instance, session, 1, &delta)
        },
        ManjaStatus::OK
    );
    let sink = ManjaHighlightSinkV1 {
        struct_size: size_of::<ManjaHighlightSinkV1>() as u32,
        user_data: ptr::null_mut(),
        emit: None,
    };
    // SAFETY: service instance is live and sink is borrowed for this call.
    assert_eq!(
        unsafe {
            (service.highlight.expect("highlight callback"))(
                service.instance,
                session,
                1,
                1,
                ManjaByteRange::new(0, 4),
                &sink,
            )
        },
        ManjaStatus::OK
    );
    let destroy = service.destroy_session.expect("destroy_session callback");
    // SAFETY: service instance is live and session belongs to the handler.
    unsafe { destroy(service.instance, session) };
    assert_eq!(handler.create_calls.load(Ordering::SeqCst), 1);
    assert_eq!(handler.apply_calls.load(Ordering::SeqCst), 1);
    assert_eq!(handler.highlight_calls.load(Ordering::SeqCst), 1);
    assert_eq!(handler.destroy_calls.load(Ordering::SeqCst), 1);

    handler.panic_create.store(true, Ordering::SeqCst);
    handler.panic_apply.store(true, Ordering::SeqCst);
    handler.panic_highlight.store(true, Ordering::SeqCst);
    handler.panic_destroy.store(true, Ordering::SeqCst);
    // SAFETY: all pointers reference live test values for this call.
    assert_eq!(
        unsafe {
            create(
                service.instance,
                &host,
                ManjaString::from_text("test"),
                1,
                1,
                &mut session,
            )
        },
        ManjaStatus::INTERNAL
    );
    // SAFETY: service instance is live and delta is borrowed for this call.
    assert_eq!(
        unsafe {
            (service.apply_edit.expect("apply_edit callback"))(service.instance, session, 1, &delta)
        },
        ManjaStatus::INTERNAL
    );
    // SAFETY: service instance is live and sink is borrowed for this call.
    assert_eq!(
        unsafe {
            (service.highlight.expect("highlight callback"))(
                service.instance,
                session,
                1,
                1,
                ManjaByteRange::new(0, 4),
                &sink,
            )
        },
        ManjaStatus::INTERNAL
    );
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // SAFETY: service instance is live and destroy panics are caught.
        unsafe { destroy(service.instance, session) };
    }));
    assert!(result.is_ok());

    // Null context is rejected by the generated trampolines before dispatch.
    // SAFETY: null context pointers are invalid arguments.
    assert_eq!(
        unsafe {
            create(
                ptr::null_mut(),
                &host,
                ManjaString::from_text("test"),
                1,
                1,
                &mut session,
            )
        },
        ManjaStatus::INVALID_ARGUMENT
    );
    // SAFETY: null context pointer is an invalid argument.
    assert_eq!(
        unsafe {
            (service.apply_edit.expect("apply_edit callback"))(ptr::null_mut(), session, 1, &delta)
        },
        ManjaStatus::INVALID_ARGUMENT
    );
    // SAFETY: null context pointer is an invalid argument.
    assert_eq!(
        unsafe {
            (service.highlight.expect("highlight callback"))(
                ptr::null_mut(),
                session,
                1,
                1,
                ManjaByteRange::new(0, 4),
                &sink,
            )
        },
        ManjaStatus::INVALID_ARGUMENT
    );
    // SAFETY: null context pointer is ignored by the void callback.
    unsafe { destroy(ptr::null_mut(), session) };
}

#[test]
fn descriptor_metadata_and_exported_symbol_are_valid() {
    // SAFETY: the generated export returns a pointer to a static descriptor.
    let exported = unsafe { manja_plugin_descriptor_v1() };
    assert!(!exported.is_null());
    // SAFETY: exported points to the static descriptor owned by the plugin.
    let descriptor: &ManjaPluginDescriptorV1 = unsafe { &*exported };
    assert_eq!(
        exported,
        SyntaxPlugin::descriptor() as *const ManjaPluginDescriptorV1
    );
    assert_eq!(
        descriptor.struct_size as usize,
        size_of::<ManjaPluginDescriptorV1>()
    );
    assert_eq!(descriptor.abi_major, PluginAbi::MAJOR);
    assert_eq!(descriptor.abi_minor, PluginAbi::MINOR);
    assert_eq!(descriptor.plugin_id.to_str(), Some("syntax.tree-sitter"));
    assert!(descriptor.plugin_id.len > 0);
    assert!(!descriptor.version.as_bytes().is_empty());
    assert!(descriptor.activate.is_some());
    assert!(descriptor.deactivate.is_some());
}

#[test]
fn activate_registers_service_and_deactivate_clears_sessions() {
    let host = MockHost::new(vec![LanguageFixture::rust()]);
    host.set_document(1, 1, "fn main() {}\n");
    let guard = ActiveGuard::acquire(&host);
    let service = host.service();
    assert_eq!(
        service.struct_size as usize,
        size_of::<ManjaSyntaxServiceV1>()
    );
    assert_eq!(service.abi_major, PluginAbi::MAJOR);
    assert_eq!(service.abi_minor, PluginAbi::MINOR);
    assert!(!service.instance.is_null());
    assert!(service.create_session.is_some());
    assert!(service.apply_edit.is_some());
    assert!(service.highlight.is_some());
    assert!(service.destroy_session.is_some());

    let (status, session) = host.create_session(&service, "rust", 1, 1);
    assert_eq!(status, ManjaStatus::OK);
    assert_ne!(session, 0);

    // Deactivate clears sessions; the old vtable call must fail safely.
    // SAFETY: deactivate takes no pointers.
    let deactivate_status = unsafe {
        (SyntaxPlugin::descriptor()
            .deactivate
            .expect("deactivate callback"))()
    };
    assert_eq!(deactivate_status, ManjaStatus::OK);
    let mut captured = SinkState::default();
    let sink = captured.vtable();
    let status = host.highlight(&service, session, 1, 1, ManjaByteRange::new(0, 12), &sink);
    assert_eq!(status, ManjaStatus::INVALID_STATE);

    // Reactivation after deactivation works.
    let api = host.api_full();
    // SAFETY: mock API is valid for the call.
    let status = unsafe {
        (SyntaxPlugin::descriptor()
            .activate
            .expect("activate callback"))(&api)
    };
    assert_eq!(status, ManjaStatus::OK);
    drop(guard);
}

#[test]
fn empty_highlight_query_emits_empty_batch() {
    let host = MockHost::new(vec![LanguageFixture::new(
        "empty",
        "",
        "",
        "",
        "",
        Some(MockHost::rust_grammar),
    )]);
    host.set_document(1, 1, "fn main() {}\n");
    let _guard = ActiveGuard::acquire(&host);
    let service = host.service();
    let (status, session) = host.create_session(&service, "empty", 1, 1);
    assert_eq!(status, ManjaStatus::OK);
    let mut captured = SinkState::default();
    let sink = captured.vtable();
    let status = host.highlight(&service, session, 1, 1, ManjaByteRange::new(0, 13), &sink);
    assert_eq!(status, ManjaStatus::OK);
    assert_eq!(captured.emit_calls, 1);
    assert!(captured.spans.is_empty());
    host.destroy_session(&service, session);
}

#[test]
fn create_and_highlight_rust_source() {
    let source = "fn main() {\n    let message = \"hello\";\n}\n";
    let host = MockHost::new(vec![LanguageFixture::rust()]);
    host.set_document(1, 1, source);
    let _guard = ActiveGuard::acquire(&host);
    let service = host.service();
    let (status, session) = host.create_session(&service, "rust", 1, 1);
    assert_eq!(status, ManjaStatus::OK);

    let mut captured = SinkState::default();
    let sink = captured.vtable();
    let status = host.highlight(
        &service,
        session,
        1,
        1,
        ManjaByteRange::new(0, source.len() as u64),
        &sink,
    );
    assert_eq!(status, ManjaStatus::OK);
    assert_eq!(captured.emit_calls, 1);
    assert!(!captured.spans.is_empty());
    assert!(!captured.names.is_empty());
    assert!(
        captured
            .spans
            .iter()
            .all(|span| span.start_byte < span.end_byte)
    );
    assert!(captured.spans.iter().all(|span| span.flags == 0));
    assert!(
        captured
            .spans
            .iter()
            .all(|span| (span.highlight_id as usize) < captured.names.len())
    );
    assert!(captured.has_span_named("keyword"));
    assert!(captured.has_span_named("string"));
    assert!(captured.has_name_containing("function"));
    host.destroy_session(&service, session);
}

#[test]
fn json_abi_14_grammar_highlights() {
    let language: tree_sitter::Language = tree_sitter_json::LANGUAGE.into();
    assert_eq!(language.abi_version(), 14);
    let source = "{\"name\": \"manja\", \"count\": 3, \"ok\": true}\n";
    let host = MockHost::new(vec![LanguageFixture::json()]);
    host.set_document(1, 1, source);
    let _guard = ActiveGuard::acquire(&host);
    let service = host.service();
    let (status, session) = host.create_session(&service, "json", 1, 1);
    assert_eq!(status, ManjaStatus::OK);
    let mut captured = SinkState::default();
    let sink = captured.vtable();
    let status = host.highlight(
        &service,
        session,
        1,
        1,
        ManjaByteRange::new(0, source.len() as u64),
        &sink,
    );
    assert_eq!(status, ManjaStatus::OK);
    assert!(!captured.spans.is_empty());
    assert!(captured.has_span_named("string"));
    assert!(captured.has_span_named("number") || captured.has_name_containing("number"));
    host.destroy_session(&service, session);
}

#[test]
fn incremental_edit_and_fallback_reparse() {
    let source_v1 = "fn main() {\n    let value = 1;\n}\n";
    let insert_offset = source_v1.len() - 2;
    let inserted = "    let text = \"incremental\";\n";
    let source_v2 = format!(
        "{}{}{}",
        &source_v1[..insert_offset],
        inserted,
        &source_v1[insert_offset..]
    );
    let delta = ManjaEditDeltaV1 {
        version: 2,
        start_byte: insert_offset as u64,
        old_end_byte: insert_offset as u64,
        new_end_byte: (insert_offset + inserted.len()) as u64,
    };

    // Incremental path: both old and new versions are readable.
    let host = MockHost::new(vec![LanguageFixture::rust()]);
    host.set_document(1, 1, source_v1);
    host.set_document(1, 2, &source_v2);
    {
        let _guard = ActiveGuard::acquire(&host);
        let service = host.service();
        let (status, session) = host.create_session(&service, "rust", 1, 1);
        assert_eq!(status, ManjaStatus::OK);
        let status = host.apply_edit(&service, session, 1, &delta);
        assert_eq!(status, ManjaStatus::OK);
        // Replaying the same version is stale and leaves the session intact.
        let stale = host.apply_edit(&service, session, 1, &delta);
        assert_ne!(stale, ManjaStatus::OK);
        let mut stale_captured = SinkState::default();
        let stale_sink = stale_captured.vtable();
        let stale_highlight = host.highlight(
            &service,
            session,
            1,
            1,
            ManjaByteRange::new(0, source_v1.len() as u64),
            &stale_sink,
        );
        assert_ne!(stale_highlight, ManjaStatus::OK);
        let mut captured = SinkState::default();
        let sink = captured.vtable();
        let status = host.highlight(
            &service,
            session,
            1,
            2,
            ManjaByteRange::new(0, source_v2.len() as u64),
            &sink,
        );
        assert_eq!(status, ManjaStatus::OK);
        assert!(captured.has_span_named("string"));
        host.destroy_session(&service, session);
    }

    // Fallback path: new version is not readable at apply_edit time, so the
    // session becomes dirty and reparses lazily on highlight.
    let fallback_host = MockHost::new(vec![LanguageFixture::rust()]);
    fallback_host.set_document(1, 1, source_v1);
    let _guard = ActiveGuard::acquire(&fallback_host);
    let service = fallback_host.service();
    let (status, session) = fallback_host.create_session(&service, "rust", 1, 1);
    assert_eq!(status, ManjaStatus::OK);
    let status = fallback_host.apply_edit(&service, session, 1, &delta);
    assert_eq!(status, ManjaStatus::OK);
    fallback_host.set_document(1, 2, &source_v2);
    let mut captured = SinkState::default();
    let sink = captured.vtable();
    let status = fallback_host.highlight(
        &service,
        session,
        1,
        2,
        ManjaByteRange::new(0, source_v2.len() as u64),
        &sink,
    );
    assert_eq!(status, ManjaStatus::OK);
    assert!(captured.has_span_named("string"));
    fallback_host.destroy_session(&service, session);
}

#[test]
fn visible_range_filtering() {
    let source = "fn first() -> i32 {\n    1\n}\n\nfn second() -> i32 {\n    2\n}\n";
    let split = source.find("fn second").expect("second function");
    let host = MockHost::new(vec![LanguageFixture::rust()]);
    host.set_document(1, 1, source);
    let _guard = ActiveGuard::acquire(&host);
    let service = host.service();
    let (status, session) = host.create_session(&service, "rust", 1, 1);
    assert_eq!(status, ManjaStatus::OK);

    let mut full = SinkState::default();
    let full_sink = full.vtable();
    let status = host.highlight(
        &service,
        session,
        1,
        1,
        ManjaByteRange::new(0, source.len() as u64),
        &full_sink,
    );
    assert_eq!(status, ManjaStatus::OK);

    let mut visible = SinkState::default();
    let visible_sink = visible.vtable();
    let status = host.highlight(
        &service,
        session,
        1,
        1,
        ManjaByteRange::new(0, split as u64),
        &visible_sink,
    );
    assert_eq!(status, ManjaStatus::OK);
    assert!(!visible.spans.is_empty());
    assert!(
        visible
            .spans
            .iter()
            .all(|span| span.end_byte <= split as u64)
    );
    assert!(visible.spans.len() < full.spans.len());

    let mut empty = SinkState::default();
    let empty_sink = empty.vtable();
    let status = host.highlight(
        &service,
        session,
        1,
        1,
        ManjaByteRange::new(0, 0),
        &empty_sink,
    );
    assert_eq!(status, ManjaStatus::OK);
    assert!(empty.spans.is_empty());
    assert_eq!(empty.emit_calls, 1);

    let mut out_of_bounds = SinkState::default();
    let oob_sink = out_of_bounds.vtable();
    let status = host.highlight(
        &service,
        session,
        1,
        1,
        ManjaByteRange::new(0, source.len() as u64 + 1),
        &oob_sink,
    );
    assert_eq!(status, ManjaStatus::INVALID_ARGUMENT);
    host.destroy_session(&service, session);
}

#[test]
fn malformed_source_is_handled_without_panic() {
    let source = "fn main( {\n    let x = ;\n    ???\n";
    let host = MockHost::new(vec![LanguageFixture::rust()]);
    host.set_document(1, 1, source);
    let _guard = ActiveGuard::acquire(&host);
    let service = host.service();
    let (status, session) = host.create_session(&service, "rust", 1, 1);
    assert_eq!(status, ManjaStatus::OK);
    let mut captured = SinkState::default();
    let sink = captured.vtable();
    let status = host.highlight(
        &service,
        session,
        1,
        1,
        ManjaByteRange::new(0, source.len() as u64),
        &sink,
    );
    assert_eq!(status, ManjaStatus::OK);
    assert!(!captured.spans.is_empty());
    assert!(captured.has_span_named("keyword"));
    host.destroy_session(&service, session);
}

#[test]
fn injection_resolves_language_through_host() {
    let source = "# Title\n\n```rust\nfn injected() -> i32 {\n    42\n}\n```\n";
    let host = MockHost::new(vec![LanguageFixture::markdown(), LanguageFixture::rust()]);
    host.set_document(1, 1, source);
    let _guard = ActiveGuard::acquire(&host);
    let service = host.service();
    let (status, session) = host.create_session(&service, "markdown", 1, 1);
    assert_eq!(status, ManjaStatus::OK);
    let mut captured = SinkState::default();
    let sink = captured.vtable();
    let status = host.highlight(
        &service,
        session,
        1,
        1,
        ManjaByteRange::new(0, source.len() as u64),
        &sink,
    );
    assert_eq!(status, ManjaStatus::OK);
    let content_start = source.find("fn injected").expect("injected code");
    let content_end = source[content_start..]
        .find("\n```")
        .map(|offset| content_start + offset)
        .expect("closing fence");
    assert!(captured.spans.iter().any(|span| {
        captured
            .names
            .get(span.highlight_id as usize)
            .is_some_and(|name| name.starts_with("keyword"))
            && span.start_byte >= content_start as u64
            && span.end_byte <= content_end as u64
    }));
    host.destroy_session(&service, session);
}

#[test]
fn stale_unknown_language_and_invalid_descriptors() {
    let host = MockHost::new(vec![
        LanguageFixture::rust(),
        LanguageFixture::new("badabidesc", "", "", "", "", Some(MockHost::rust_grammar))
            .with_grammar_abi(14),
        LanguageFixture::new("badabi", "", "", "", "", Some(MockHost::rust_grammar))
            .with_descriptor_abi_major(2),
        LanguageFixture::new("nogrammar", "", "", "", "", None),
        LanguageFixture::new(
            "badquery",
            "(not_a_real_node) @broken",
            "",
            "",
            "",
            Some(MockHost::rust_grammar),
        ),
        LanguageFixture::new("tiny", "", "", "", "", Some(MockHost::rust_grammar))
            .with_struct_size(4),
    ]);
    host.set_document(1, 1, "fn main() {}\n");
    let _guard = ActiveGuard::acquire(&host);
    let service = host.service();

    let (unknown, session) = host.create_session(&service, "not-a-language", 1, 1);
    assert_eq!(unknown, ManjaStatus::NOT_FOUND);
    assert_eq!(session, 0);
    let (status, session) = host.create_session(&service, "rust", 1, 1);
    assert_eq!(status, ManjaStatus::OK);
    assert_eq!(
        host.create_session(&service, "badabidesc", 1, 1).0,
        ManjaStatus::INVALID_ARGUMENT
    );
    assert_eq!(
        host.create_session(&service, "badabi", 1, 1).0,
        ManjaStatus::ABI_MISMATCH
    );
    assert_eq!(
        host.create_session(&service, "nogrammar", 1, 1).0,
        ManjaStatus::INVALID_ARGUMENT
    );
    assert_eq!(
        host.create_session(&service, "badquery", 1, 1).0,
        ManjaStatus::INVALID_ARGUMENT
    );
    assert_eq!(
        host.create_session(&service, "tiny", 1, 1).0,
        ManjaStatus::INVALID_ARGUMENT
    );

    let mut captured = SinkState::default();
    let sink = captured.vtable();
    assert_eq!(
        host.highlight(&service, session, 1, 0, ManjaByteRange::new(0, 12), &sink),
        ManjaStatus::INVALID_ARGUMENT
    );
    assert_eq!(
        host.highlight(&service, session, 1, 3, ManjaByteRange::new(0, 12), &sink),
        ManjaStatus::NOT_FOUND
    );
    assert_eq!(
        host.apply_edit(
            &service,
            session,
            1,
            &ManjaEditDeltaV1 {
                version: 1,
                start_byte: 0,
                old_end_byte: 0,
                new_end_byte: 0,
            }
        ),
        ManjaStatus::INVALID_ARGUMENT
    );
    host.destroy_session(&service, session);
}

#[test]
fn invalid_arguments_and_wrong_struct_sizes_do_not_panic() {
    let host = MockHost::new(vec![LanguageFixture::rust()]);
    host.set_document(1, 1, "fn main() {}\n");
    let lock = FFI_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let descriptor = SyntaxPlugin::descriptor();
    let activate = descriptor.activate.expect("activate callback");
    // SAFETY: null pointer is an invalid argument for activation.
    assert_eq!(
        unsafe { activate(ptr::null()) },
        ManjaStatus::INVALID_ARGUMENT
    );
    let mut api = host.api_full();
    api.struct_size = 0;
    // SAFETY: pointer is valid; struct_size is intentionally wrong.
    assert_eq!(unsafe { activate(&api) }, ManjaStatus::INVALID_ARGUMENT);
    let mut api = host.api_full();
    api.abi_major = PluginAbi::MAJOR + 1;
    // SAFETY: pointer is valid; ABI major is intentionally wrong.
    assert_eq!(unsafe { activate(&api) }, ManjaStatus::ABI_MISMATCH);
    let mut api = host.api_full();
    api.register_syntax_service = None;
    // SAFETY: pointer is valid; callback is intentionally missing.
    assert_eq!(unsafe { activate(&api) }, ManjaStatus::INVALID_ARGUMENT);
    drop(lock);

    let guard = ActiveGuard::acquire(&host);
    let service = host.service();
    let create = service.create_session.expect("create_session callback");
    let mut out_session = 123u64;

    // Null out session.
    // SAFETY: null output pointer is an invalid argument.
    assert_eq!(
        unsafe {
            create(
                service.instance,
                &host.api_full(),
                ManjaString::from_text("rust"),
                1,
                1,
                ptr::null_mut(),
            )
        },
        ManjaStatus::INVALID_ARGUMENT
    );
    // Null host pointer.
    // SAFETY: null host pointer is an invalid argument.
    assert_eq!(
        unsafe {
            create(
                service.instance,
                ptr::null(),
                ManjaString::from_text("rust"),
                1,
                1,
                &mut out_session,
            )
        },
        ManjaStatus::INVALID_ARGUMENT
    );
    // Wrong host struct size.
    let mut tiny_api = host.api_full();
    tiny_api.struct_size = 4;
    // SAFETY: pointer is valid; struct_size is intentionally wrong.
    assert_eq!(
        unsafe {
            create(
                service.instance,
                &tiny_api,
                ManjaString::from_text("rust"),
                1,
                1,
                &mut out_session,
            )
        },
        ManjaStatus::INVALID_ARGUMENT
    );
    // Invalid language id UTF-8 and empty id.
    // SAFETY: pointer is valid; string bytes are intentionally invalid.
    assert_eq!(
        unsafe {
            create(
                service.instance,
                &host.api_full(),
                ManjaString::from_bytes(&[0xff]),
                1,
                1,
                &mut out_session,
            )
        },
        ManjaStatus::INVALID_ARGUMENT
    );
    // SAFETY: pointer is valid; empty string is an invalid language id.
    assert_eq!(
        unsafe {
            create(
                service.instance,
                &host.api_full(),
                ManjaString::empty(),
                1,
                1,
                &mut out_session,
            )
        },
        ManjaStatus::INVALID_ARGUMENT
    );
    // Null instance pointer is rejected by the generated trampoline.
    // SAFETY: null instance pointer is an invalid argument.
    assert_eq!(
        unsafe {
            create(
                ptr::null_mut(),
                &host.api_full(),
                ManjaString::from_text("rust"),
                1,
                1,
                &mut out_session,
            )
        },
        ManjaStatus::INVALID_ARGUMENT
    );

    let (status, session) = host.create_session(&service, "rust", 1, 1);
    assert_eq!(status, ManjaStatus::OK);

    // Null delta and unknown sessions.
    // SAFETY: null delta pointer is an invalid argument.
    assert_eq!(
        unsafe {
            (service.apply_edit.expect("apply_edit callback"))(
                service.instance,
                session,
                1,
                ptr::null(),
            )
        },
        ManjaStatus::INVALID_ARGUMENT
    );
    let delta = ManjaEditDeltaV1 {
        version: 2,
        start_byte: 0,
        old_end_byte: 0,
        new_end_byte: 0,
    };
    // SAFETY: null instance pointer is rejected before dispatch.
    assert_eq!(
        unsafe {
            (service.apply_edit.expect("apply_edit callback"))(ptr::null_mut(), session, 1, &delta)
        },
        ManjaStatus::INVALID_ARGUMENT
    );
    assert_eq!(
        host.apply_edit(&service, 9999, 1, &delta),
        ManjaStatus::NOT_FOUND
    );

    // Invalid sink variants and highlight arguments.
    let mut captured = SinkState::default();
    let mut sink = captured.vtable();
    let highlight = service.highlight.expect("highlight callback");
    // SAFETY: null instance pointer is rejected before dispatch.
    assert_eq!(
        unsafe {
            highlight(
                ptr::null_mut(),
                session,
                1,
                1,
                ManjaByteRange::new(0, 12),
                &sink,
            )
        },
        ManjaStatus::INVALID_ARGUMENT
    );
    // SAFETY: null sink pointer is an invalid argument.
    assert_eq!(
        unsafe {
            highlight(
                service.instance,
                session,
                1,
                1,
                ManjaByteRange::new(0, 12),
                ptr::null(),
            )
        },
        ManjaStatus::INVALID_ARGUMENT
    );
    sink.struct_size = 0;
    // SAFETY: pointer is valid; struct_size is intentionally wrong.
    assert_eq!(
        unsafe {
            highlight(
                service.instance,
                session,
                1,
                1,
                ManjaByteRange::new(0, 12),
                &sink,
            )
        },
        ManjaStatus::INVALID_ARGUMENT
    );
    let mut no_emit = captured.vtable();
    no_emit.emit = None;
    // SAFETY: pointer is valid; emit callback is intentionally missing.
    assert_eq!(
        unsafe {
            highlight(
                service.instance,
                session,
                1,
                1,
                ManjaByteRange::new(0, 12),
                &no_emit,
            )
        },
        ManjaStatus::INVALID_ARGUMENT
    );
    let sink = captured.vtable();
    assert_eq!(
        host.highlight(&service, 9999, 1, 1, ManjaByteRange::new(0, 12), &sink),
        ManjaStatus::NOT_FOUND
    );
    assert_eq!(
        host.highlight(&service, session, 1, 1, ManjaByteRange::new(5, 2), &sink),
        ManjaStatus::INVALID_ARGUMENT
    );
    assert_eq!(
        host.highlight(&service, session, 1, 1, ManjaByteRange::new(0, 14), &sink),
        ManjaStatus::INVALID_ARGUMENT
    );
    // Wrong document handle.
    assert_eq!(
        host.highlight(&service, session, 2, 1, ManjaByteRange::new(0, 12), &sink),
        ManjaStatus::INVALID_ARGUMENT
    );

    // Destroy unknown/null sessions is a safe no-op.
    host.destroy_session(&service, 9999);
    // SAFETY: null instance is ignored safely by destroy_session.
    unsafe {
        (service.destroy_session.expect("destroy_session callback"))(ptr::null_mut(), session);
    }
    host.destroy_session(&service, session);
    let mut captured = SinkState::default();
    let sink = captured.vtable();
    assert_eq!(
        host.highlight(&service, session, 1, 1, ManjaByteRange::new(0, 12), &sink),
        ManjaStatus::NOT_FOUND
    );
    drop(guard);
}

#[test]
fn pure_rust_session_folds_outline_and_text_snapshot() {
    let fixture = LanguageFixture::rust();
    let source = "fn helper(x: i32) -> i32 {\n    if x > 0 {\n        x + 1\n    } else {\n        x - 1\n    }\n}\n\nstruct Thing {\n    value: i32,\n}\n";
    let session =
        SyntaxSession::from_descriptor(&fixture.descriptor, 1, source).expect("pure Rust session");
    assert_eq!(session.language_id(), "rust");
    let snapshot = session.full_snapshot(source).expect("snapshot");
    assert!(!snapshot.folds().is_empty());
    assert!(
        snapshot
            .outline()
            .iter()
            .any(|item| item.name == "helper" && item.kind == "function")
    );
    assert!(
        snapshot
            .outline()
            .iter()
            .any(|item| item.name == "Thing" && item.kind == "class")
    );

    let old = "fn main() {\n    let value = 1;\n}\n";
    let new = old.replace("1", "42");
    let offset = old.find('1').expect("digit");
    let mut session =
        SyntaxSession::from_descriptor(&fixture.descriptor, 1, old).expect("pure session");
    let edit = ByteEdit::replace(offset, 1, 2);
    session
        .apply_byte_edit(2, edit, old, &new)
        .expect("apply byte edit");
    assert_eq!(session.version(), 2);
    let edited = session
        .snapshot(&new, SnapshotOptions::full())
        .expect("edited snapshot");
    assert!(!edited.has_errors());

    let road = "fn main() {}\n";
    let rope = floem_rope::Rope::from(road);
    let string = road.to_owned();
    assert_eq!(TextSnapshot::slice_to_cow(&rope, 0..2).as_ref(), "fn");
    assert_eq!(TextSnapshot::slice_to_cow(&string, 0..2).as_ref(), "fn");
    assert_eq!(
        TextSnapshot::point_at(&rope, 11),
        TextSnapshot::point_at(road, 11)
    );
}

#[test]
fn malformed_descriptor_does_not_panic_pure_api() {
    let fixture = LanguageFixture::rust().with_descriptor_abi_major(2);
    let error = SyntaxSession::from_descriptor(&fixture.descriptor, 1, "fn main() {}\n")
        .expect_err("descriptor ABI mismatch");
    assert_eq!(error.status_code(), ManjaStatus::ABI_MISMATCH);
}

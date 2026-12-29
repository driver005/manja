use super::*;
use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr;

use abi::{HostGlue, HostHandler, ManjaDocumentServiceV1, ManjaSyntaxServiceV1};

struct TestLanguage {
    id: String,
    highlights: String,
    injections: String,
    locals: String,
    tags: String,
    descriptor: ManjaLanguageDescriptorV1,
}

impl TestLanguage {
    fn new(id: &str) -> Self {
        let id = id.to_owned();
        let highlights = tree_sitter_rust::HIGHLIGHTS_QUERY.to_owned();
        let injections = String::new();
        let locals = String::new();
        let tags = String::new();
        let mut descriptor = ManjaLanguageDescriptorV1::empty();
        descriptor.id = ManjaString::from_text(&id);
        descriptor.display_name = ManjaString::from_text(&id);
        descriptor.highlights_query = ManjaString::from_text(&highlights);
        descriptor.injections_query = ManjaString::from_text(&injections);
        descriptor.locals_query = ManjaString::from_text(&locals);
        descriptor.tags_query = ManjaString::from_text(&tags);
        descriptor.get_grammar = Some(Self::grammar);
        Self {
            id,
            highlights,
            injections,
            locals,
            tags,
            descriptor,
        }
    }

    unsafe extern "C" fn grammar() -> *const c_void {
        let grammar = tree_sitter_rust::LANGUAGE.into_raw();
        // SAFETY: official grammar function returns a static language pointer.
        unsafe { grammar() }.cast::<c_void>()
    }
}

impl Drop for TestLanguage {
    fn drop(&mut self) {
        let _ = (
            &self.id,
            &self.highlights,
            &self.injections,
            &self.locals,
            &self.tags,
        );
    }
}

struct TestState {
    language: Option<Box<TestLanguage>>,
    version: u64,
    bytes: Vec<u8>,
    find_calls: usize,
    register_calls: usize,
    register_status: Option<i32>,
    find_status: Option<i32>,
    find_null: bool,
    length_status: Option<i32>,
    length_override: Option<u64>,
    read_status: Option<i32>,
    read_zero: bool,
    read_bogus_written: bool,
    read_chunk: Option<usize>,
}

impl Default for TestState {
    fn default() -> Self {
        Self {
            language: None,
            version: 1,
            bytes: Vec::new(),
            find_calls: 0,
            register_calls: 0,
            register_status: None,
            find_status: None,
            find_null: false,
            length_status: None,
            length_override: None,
            read_status: None,
            read_zero: false,
            read_bogus_written: false,
            read_chunk: None,
        }
    }
}

struct TestHost {
    state: Mutex<TestState>,
}

impl TestHost {
    fn new(language: Option<TestLanguage>, bytes: &[u8]) -> Box<Self> {
        let state = TestState {
            language: language.map(Box::new),
            bytes: bytes.to_vec(),
            ..TestState::default()
        };
        Box::new(Self {
            state: Mutex::new(state),
        })
    }

    fn state(&self) -> MutexGuard<'_, TestState> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn api(&mut self) -> ManjaHostApiV1 {
        let pointer: *mut Self = self;
        // SAFETY: the Box allocation keeps `self` alive while the API is used.
        unsafe { HostGlue::with_handler(pointer) }
    }

    fn dummy_service() -> ManjaSyntaxServiceV1 {
        ManjaSyntaxServiceV1 {
            struct_size: size_of::<ManjaSyntaxServiceV1>() as u32,
            abi_major: PluginAbi::MAJOR,
            abi_minor: PluginAbi::MINOR,
            instance: ptr::null_mut(),
            create_session: None,
            apply_edit: None,
            highlight: None,
            destroy_session: None,
        }
    }
}

impl HostHandler for TestHost {
    fn log(&self, _level: i32, _message: ManjaString) {}

    fn register_language(&self, _language: *const ManjaLanguageDescriptorV1) -> i32 {
        ManjaStatus::OK
    }

    fn register_syntax_service(&self, service: *const ManjaSyntaxServiceV1) -> i32 {
        if service.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        let mut state = self.state();
        state.register_calls += 1;
        state.register_status.unwrap_or(ManjaStatus::OK)
    }

    fn register_document_service(&self, _service: *const ManjaDocumentServiceV1) -> i32 {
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
        let Some(id) = language_id.to_str() else {
            return ManjaStatus::INVALID_ARGUMENT;
        };
        let mut state = self.state();
        state.find_calls += 1;
        if let Some(status) = state.find_status {
            return status;
        }
        if state.find_null {
            // SAFETY: out_language is non-null.
            unsafe {
                out_language.write(ptr::null());
            }
            return ManjaStatus::OK;
        }
        let matching = state
            .language
            .as_ref()
            .filter(|language| language.id == id)
            .map(|language| &language.descriptor as *const ManjaLanguageDescriptorV1);
        match matching {
            Some(pointer) => {
                // SAFETY: out_language is non-null.
                unsafe {
                    out_language.write(pointer);
                }
                ManjaStatus::OK
            }
            None => {
                // SAFETY: out_language is non-null.
                unsafe {
                    out_language.write(ptr::null());
                }
                ManjaStatus::NOT_FOUND
            }
        }
    }

    fn document_length(&self, _document: u64, version: u64, out_length: *mut u64) -> i32 {
        if out_length.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        let state = self.state();
        if let Some(status) = state.length_status {
            return status;
        }
        if let Some(length) = state.length_override {
            // SAFETY: out_length is non-null.
            unsafe {
                out_length.write(length);
            }
            return ManjaStatus::OK;
        }
        if version != state.version {
            return ManjaStatus::NOT_FOUND;
        }
        // SAFETY: out_length is non-null.
        unsafe {
            out_length.write(state.bytes.len() as u64);
        }
        ManjaStatus::OK
    }

    fn document_read(
        &self,
        _document: u64,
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
        let state = self.state();
        if let Some(status) = state.read_status {
            return status;
        }
        if state.read_zero {
            // SAFETY: out_written is non-null.
            unsafe {
                out_written.write(0);
            }
            return ManjaStatus::OK;
        }
        if version != state.version {
            return ManjaStatus::NOT_FOUND;
        }
        if state.read_bogus_written {
            // SAFETY: out_written is non-null.
            unsafe {
                out_written.write(capacity + 1);
            }
            return ManjaStatus::OK;
        }
        if start > state.bytes.len() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        let mut count = (state.bytes.len() - start).min(capacity);
        if let Some(chunk) = state.read_chunk {
            count = count.min(chunk);
        }
        if count > 0 {
            // SAFETY: buffer has capacity bytes and source has count bytes.
            unsafe {
                ptr::copy_nonoverlapping(state.bytes[start..].as_ptr(), buffer, count);
            }
        }
        // SAFETY: out_written is non-null.
        unsafe {
            out_written.write(count);
        }
        ManjaStatus::OK
    }
}

#[test]
fn host_binding_validates_raw_tables_and_statuses() {
    // SAFETY: null pointer is rejected.
    assert_eq!(
        unsafe { HostBinding::from_raw(ptr::null()) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );

    let mut host = TestHost::new(None, b"");
    let mut api = host.api();
    api.struct_size = 4;
    // SAFETY: pointer is valid; struct_size is intentionally wrong.
    assert_eq!(
        unsafe { HostBinding::from_raw(&api) }.err(),
        Some(ManjaStatus::INVALID_ARGUMENT)
    );

    let mut api = host.api();
    api.abi_major = PluginAbi::MAJOR + 1;
    // SAFETY: pointer is valid; ABI major is intentionally wrong.
    assert_eq!(
        unsafe { HostBinding::from_raw(&api) }.err(),
        Some(ManjaStatus::ABI_MISMATCH)
    );

    for clear in 0..3 {
        let mut api = host.api();
        match clear {
            0 => api.find_language = None,
            1 => api.document_length = None,
            _ => api.document_read = None,
        }
        // SAFETY: pointer is valid; a required callback is missing.
        assert_eq!(
            unsafe { HostBinding::from_raw(&api) }.err(),
            Some(ManjaStatus::INVALID_ARGUMENT)
        );
    }

    let empty_api = ManjaHostApiV1 {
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
        register_document_service: None,
    };
    let binding = HostBinding { api: empty_api };
    assert!(!binding.can_register_syntax_service());
    assert_eq!(
        binding.register_syntax_service(&TestHost::dummy_service()),
        ManjaStatus::INVALID_ARGUMENT
    );
    assert_eq!(
        binding.find_language("x"),
        Err(ManjaStatus::INVALID_ARGUMENT)
    );
    assert_eq!(
        binding.document_length(1, 1),
        Err(ManjaStatus::INVALID_ARGUMENT)
    );
    let mut buffer = [0u8; 4];
    assert_eq!(
        binding.document_read(1, 1, 0, &mut buffer),
        Err(ManjaStatus::INVALID_ARGUMENT)
    );

    let mut host = TestHost::new(None, b"");
    let api = host.api();
    // SAFETY: valid host API with all required callbacks.
    let binding = unsafe { HostBinding::from_raw(&api) }.expect("binding");
    assert!(binding.can_register_syntax_service());
    let service = TestHost::dummy_service();
    host.state().register_status = Some(ManjaStatus::OK);
    assert_eq!(binding.register_syntax_service(&service), ManjaStatus::OK);
    host.state().register_status = Some(ManjaStatus::UNSUPPORTED);
    assert_eq!(
        binding.register_syntax_service(&service),
        ManjaStatus::UNSUPPORTED
    );
    host.state().register_status = Some(42);
    assert_eq!(
        binding.register_syntax_service(&service),
        ManjaStatus::INTERNAL
    );
    assert_eq!(host.state().register_calls, 3);

    assert_eq!(
        HostBinding::normalize_status(ManjaStatus::OK),
        ManjaStatus::OK
    );
    for status in -9..0 {
        assert_eq!(HostBinding::normalize_status(status), status);
    }
    for status in [1, 42, -10, i32::MIN, i32::MAX] {
        assert_eq!(HostBinding::normalize_status(status), ManjaStatus::INTERNAL);
    }
}

#[test]
fn host_binding_callback_results_and_missing_callbacks() {
    let language = TestLanguage::new("rust");
    let mut host = TestHost::new(Some(language), b"abcdef");
    let api = host.api();
    // SAFETY: valid host API.
    let binding = unsafe { HostBinding::from_raw(&api) }.expect("binding");

    let pointer = binding.find_language("rust").expect("language");
    assert!(!pointer.is_null());
    assert_eq!(
        binding.find_language("missing"),
        Err(ManjaStatus::NOT_FOUND)
    );
    host.state().find_status = Some(ManjaStatus::UNSUPPORTED);
    assert_eq!(binding.find_language("rust"), Err(ManjaStatus::UNSUPPORTED));
    host.state().find_status = Some(99);
    assert_eq!(binding.find_language("rust"), Err(ManjaStatus::INTERNAL));
    host.state().find_status = None;
    host.state().find_null = true;
    assert_eq!(binding.find_language("rust"), Err(ManjaStatus::NOT_FOUND));
    host.state().find_null = false;

    assert_eq!(binding.document_length(1, 1), Ok(6));
    assert_eq!(binding.document_length(1, 2), Err(ManjaStatus::NOT_FOUND));
    host.state().length_status = Some(ManjaStatus::NOT_FOUND);
    assert_eq!(binding.document_length(1, 1), Err(ManjaStatus::NOT_FOUND));
    host.state().length_status = Some(42);
    assert_eq!(binding.document_length(1, 1), Err(ManjaStatus::INTERNAL));
    host.state().length_status = None;
    host.state().length_override = Some(77);
    assert_eq!(binding.document_length(1, 1), Ok(77));
    host.state().length_override = None;

    let mut buffer = [0u8; 2];
    assert_eq!(binding.document_read(1, 1, 1, &mut buffer), Ok(2));
    assert_eq!(&buffer, b"bc");
    host.state().read_status = Some(ManjaStatus::PLUGIN);
    assert_eq!(
        binding.document_read(1, 1, 0, &mut buffer),
        Err(ManjaStatus::PLUGIN)
    );
    host.state().read_status = Some(42);
    assert_eq!(
        binding.document_read(1, 1, 0, &mut buffer),
        Err(ManjaStatus::INTERNAL)
    );
    host.state().read_status = None;
    host.state().read_bogus_written = true;
    assert_eq!(
        binding.document_read(1, 1, 0, &mut buffer),
        Err(ManjaStatus::INTERNAL)
    );
    host.state().read_bogus_written = false;
    assert_eq!(
        binding.document_read(1, 2, 0, &mut buffer),
        Err(ManjaStatus::NOT_FOUND)
    );
    assert_eq!(
        binding.document_read(1, 1, 99, &mut buffer),
        Err(ManjaStatus::INVALID_ARGUMENT)
    );
}

#[test]
fn host_text_snapshot_adapter_and_error_status() {
    let mut host = TestHost::new(None, "aé\nline2\n".as_bytes());
    let api = host.api();
    // SAFETY: valid host API.
    let binding = unsafe { HostBinding::from_raw(&api) }.expect("binding");
    let text = HostText::new(binding, 1, 1).expect("host text");
    assert_eq!(text.len(), 10);
    assert_eq!(text.error_status(), ManjaStatus::OK);
    let mut raw = Vec::new();
    assert_eq!(text.read_raw(0..4, &mut raw), Ok(()));
    assert_eq!(raw, b"a\xc3\xa9\n");
    assert_eq!(TextSnapshot::slice_to_cow(&text, 0..4).as_ref(), "aé\n");
    assert_eq!(text.read_byte(0), Some(b'a'));
    assert_eq!(text.read_byte(10), None);
    assert!(text.is_char_boundary(0));
    assert!(text.is_char_boundary(1));
    assert!(!text.is_char_boundary(2));
    assert!(text.is_char_boundary(3));
    assert!(text.is_char_boundary(4));
    assert!(text.is_char_boundary(9));
    assert!(text.is_char_boundary(10));
    assert!(!text.is_char_boundary(11));
    assert_eq!(TextSnapshot::point_at(&text, 0), LineColumn::new(0, 0));
    assert_eq!(TextSnapshot::point_at(&text, 2), LineColumn::new(0, 2));
    assert_eq!(TextSnapshot::point_at(&text, 4), LineColumn::new(1, 0));
    assert_eq!(TextSnapshot::point_at(&text, 9), LineColumn::new(1, 5));
    assert_eq!(TextSnapshot::point_at(&text, 10), LineColumn::new(2, 0));
    assert_eq!(TextSnapshot::point_at(&text, 100), LineColumn::new(2, 0));

    host.state().length_status = Some(ManjaStatus::UNSUPPORTED);
    assert_eq!(
        HostText::new(binding, 1, 1).err(),
        Some(ManjaStatus::UNSUPPORTED)
    );
    host.state().length_status = Some(42);
    assert_eq!(
        HostText::new(binding, 1, 1).err(),
        Some(ManjaStatus::INTERNAL)
    );
    host.state().length_status = None;
    assert_eq!(
        HostText::new(binding, 1, 99).err(),
        Some(ManjaStatus::NOT_FOUND)
    );

    let mut host = TestHost::new(None, b"abcdef");
    let api = host.api();
    // SAFETY: valid host API.
    let binding = unsafe { HostBinding::from_raw(&api) }.expect("binding");
    let text = HostText::new(binding, 1, 1).expect("host text");
    let mut out = Vec::new();
    assert_eq!(
        text.read_raw(Range { start: 2, end: 1 }, &mut out),
        Err(ManjaStatus::INVALID_ARGUMENT)
    );
    assert_eq!(text.error_status(), ManjaStatus::INVALID_ARGUMENT);
    let mut out = Vec::new();
    assert_eq!(
        text.read_raw(0..99, &mut out),
        Err(ManjaStatus::INVALID_ARGUMENT)
    );

    let mut host = TestHost::new(None, b"abc");
    host.state().read_zero = true;
    let api = host.api();
    // SAFETY: valid host API.
    let binding = unsafe { HostBinding::from_raw(&api) }.expect("binding");
    let text = HostText::new(binding, 1, 1).expect("host text");
    let mut out = Vec::new();
    assert_eq!(text.read_raw(0..1, &mut out), Err(ManjaStatus::INTERNAL));
    assert_eq!(text.error_status(), ManjaStatus::INTERNAL);
    assert_eq!(text.read_byte(0), None);
    assert_eq!(TextSnapshot::slice_to_cow(&text, 0..1).as_ref(), "");
    assert!(!text.is_char_boundary(1));

    let mut host = TestHost::new(None, b"abc");
    host.state().read_status = Some(ManjaStatus::PLUGIN);
    let api = host.api();
    // SAFETY: valid host API.
    let binding = unsafe { HostBinding::from_raw(&api) }.expect("binding");
    let text = HostText::new(binding, 1, 1).expect("host text");
    let mut out = Vec::new();
    assert_eq!(text.read_raw(0..1, &mut out), Err(ManjaStatus::PLUGIN));
    assert_eq!(text.error_status(), ManjaStatus::PLUGIN);
    assert_eq!(TextSnapshot::point_at(&text, 2), LineColumn::new(0, 2));

    let mut host = TestHost::new(None, b"abcdef");
    host.state().read_chunk = Some(1);
    let api = host.api();
    // SAFETY: valid host API.
    let binding = unsafe { HostBinding::from_raw(&api) }.expect("binding");
    let text = HostText::new(binding, 1, 1).expect("host text");
    let mut out = Vec::new();
    assert_eq!(text.read_raw(1..5, &mut out), Ok(()));
    assert_eq!(out, b"bcde");
    assert_eq!(text.error_status(), ManjaStatus::OK);

    let mut host = TestHost::new(None, &[0xff, b'x']);
    let api = host.api();
    // SAFETY: valid host API.
    let binding = unsafe { HostBinding::from_raw(&api) }.expect("binding");
    let text = HostText::new(binding, 1, 1).expect("host text");
    assert_eq!(TextSnapshot::slice_to_cow(&text, 0..2).as_ref(), "");
    assert_eq!(text.error_status(), ManjaStatus::INVALID_ARGUMENT);
    let text = HostText::new(binding, 1, 1).expect("host text");
    assert_eq!(
        TextSnapshot::slice_to_cow(&text, Range { start: 2, end: 1 }).as_ref(),
        ""
    );
    assert_eq!(text.error_status(), ManjaStatus::INVALID_ARGUMENT);

    let mut host = TestHost::new(None, &[0xff]);
    let api = host.api();
    // SAFETY: valid host API.
    let binding = unsafe { HostBinding::from_raw(&api) }.expect("binding");
    let text = HostText::new(binding, 1, 1).expect("host text");
    assert_eq!(TextSnapshot::point_at(&text, 0), LineColumn::new(0, 0));

    let large = format!("{}B", "a".repeat(4095));
    let mut host = TestHost::new(None, large.as_bytes());
    let api = host.api();
    // SAFETY: valid host API.
    let binding = unsafe { HostBinding::from_raw(&api) }.expect("binding");
    let text = HostText::new(binding, 1, 1).expect("host text");
    assert_eq!(
        TextSnapshot::point_at(&text, large.len()),
        LineColumn::new(0, large.len())
    );

    let multiline = format!("{}\nB", "a".repeat(4095));
    let mut host = TestHost::new(None, multiline.as_bytes());
    let api = host.api();
    // SAFETY: valid host API.
    let binding = unsafe { HostBinding::from_raw(&api) }.expect("binding");
    let text = HostText::new(binding, 1, 1).expect("host text");
    assert_eq!(
        TextSnapshot::point_at(&text, multiline.len()),
        LineColumn::new(1, 1)
    );
}

#[test]
fn host_runtime_resolver_caches_some_and_none() {
    let language = TestLanguage::new("rust");
    let mut host = TestHost::new(Some(language), b"");
    let api = host.api();
    // SAFETY: valid host API.
    let binding = unsafe { HostBinding::from_raw(&api) }.expect("binding");
    let resolver = HostRuntimeResolver::new(binding);
    assert!(resolver.resolve("").is_none());
    assert!(resolver.resolve("   ").is_none());
    assert_eq!(host.state().find_calls, 0);

    let first = resolver.resolve("rust").expect("rust runtime");
    assert_eq!(first.id, "rust");
    assert_eq!(host.state().find_calls, 1);
    let second = resolver.resolve("rust").expect("cached runtime");
    assert!(Arc::ptr_eq(&first, &second));
    let trimmed = resolver.resolve(" rust ").expect("trimmed cache hit");
    assert!(Arc::ptr_eq(&first, &trimmed));
    assert_eq!(host.state().find_calls, 1);

    assert!(resolver.resolve("missing").is_none());
    assert_eq!(host.state().find_calls, 2);
    assert!(resolver.resolve("missing").is_none());
    assert_eq!(host.state().find_calls, 2);

    assert!(resolver.load("missing").is_none());
    assert_eq!(host.state().find_calls, 3);
    assert!(resolver.load("rust").is_some());
    assert_eq!(host.state().find_calls, 4);

    let result = catch_unwind(AssertUnwindSafe(|| {
        let _guard = resolver.lock_cache();
        panic!("poison cache");
    }));
    assert!(result.is_err());
    let cache = resolver.lock_cache();
    assert!(cache.contains_key("rust"));
    assert!(cache.get("missing").is_some_and(Option::is_none));
}

#[test]
fn host_runtime_resolver_caches_invalid_descriptor_as_none() {
    let language = TestLanguage::new("bad");
    let mut host = TestHost::new(Some(language), b"");
    host.state()
        .language
        .as_mut()
        .expect("language")
        .descriptor
        .struct_size = 0;
    let api = host.api();
    // SAFETY: valid host API.
    let binding = unsafe { HostBinding::from_raw(&api) }.expect("binding");
    let resolver = HostRuntimeResolver::new(binding);
    assert!(resolver.resolve("bad").is_none());
    assert_eq!(host.state().find_calls, 1);
    assert!(resolver.resolve("bad").is_none());
    assert_eq!(host.state().find_calls, 1);
    assert!(
        resolver
            .lock_cache()
            .get("bad")
            .is_some_and(Option::is_none)
    );
}

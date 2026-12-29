use std::ffi::c_void;
use std::mem::size_of;
use std::ptr;
use std::sync::Arc;

use abi::{
    DocumentServiceGlue, DocumentServiceHandler, HostGlue, HostHandler, ManjaByteRange,
    ManjaDocumentServiceV1, ManjaEditDeltaV1, ManjaHighlightSinkV1, ManjaHostApiV1,
    ManjaLanguageDescriptorV1, ManjaStatus, ManjaString, ManjaSyntaxServiceV1, ManjaSyntaxSession,
    PluginAbi,
};

use super::{HostApi, HostContext, LogEntry, SharedHostState};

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

    unsafe extern "C" fn destroy_session(_instance: *mut c_void, _session: ManjaSyntaxSession) {}
}

struct HostDocument {
    bytes: Vec<u8>,
    length_status: Option<i32>,
    read_status: Option<i32>,
    overreport: bool,
}

impl HostDocument {
    fn new(bytes: impl Into<Vec<u8>>) -> Self {
        Self {
            bytes: bytes.into(),
            length_status: None,
            read_status: None,
            overreport: false,
        }
    }

    fn service(&mut self) -> ManjaDocumentServiceV1 {
        // SAFETY: caller keeps `self` alive while the returned vtable is used.
        unsafe { DocumentServiceGlue::<Self>::with_handler(ptr::from_mut(self)) }
    }
}

impl DocumentServiceHandler for HostDocument {
    fn length(&self, document: u64, version: u64, out_length: *mut u64) -> i32 {
        if out_length.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        if let Some(status) = self.length_status {
            return status;
        }
        if document != 7 || version != 1 {
            return ManjaStatus::NOT_FOUND;
        }
        // SAFETY: out_length was checked non-null above.
        unsafe { out_length.write(self.bytes.len() as u64) };
        ManjaStatus::OK
    }

    fn read(
        &self,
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
        if let Some(status) = self.read_status {
            return status;
        }
        if document != 7 || version != 1 {
            return ManjaStatus::NOT_FOUND;
        }
        let Ok(start) = usize::try_from(offset) else {
            return ManjaStatus::INVALID_ARGUMENT;
        };
        if start > self.bytes.len() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        let available = &self.bytes[start..];
        let count = available.len().min(capacity);
        if count > 0 {
            // SAFETY: buffer and capacity describe the caller's writable
            // buffer for the duration of the call.
            let destination = unsafe { std::slice::from_raw_parts_mut(buffer, count) };
            destination.copy_from_slice(&available[..count]);
        }
        let written = if self.overreport {
            capacity.saturating_add(1)
        } else {
            count
        };
        // SAFETY: out_written was checked non-null above.
        unsafe { out_written.write(written) };
        ManjaStatus::OK
    }
}

struct PanickingDocumentService;

impl DocumentServiceHandler for PanickingDocumentService {
    fn length(&self, _document: u64, _version: u64, _out_length: *mut u64) -> i32 {
        panic!("test document service length panic");
    }

    fn read(
        &self,
        _document: u64,
        _version: u64,
        _offset: u64,
        _buffer: *mut u8,
        _capacity: usize,
        _out_written: *mut usize,
    ) -> i32 {
        panic!("test document service read panic");
    }
}

#[test]
fn host_api_built_by_glue_fields_and_handler_dispatch() {
    let shared = Arc::new(SharedHostState::new());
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
    let register_document_service = api
        .register_document_service
        .expect("register_document_service callback");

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
        unsafe { find_language(api.host, ManjaString::from_text("missing"), &mut found) },
        ManjaStatus::NOT_FOUND
    );
    // SAFETY: null output pointer is validated by the callback.
    assert_eq!(
        unsafe { find_language(api.host, ManjaString::from_text("test"), ptr::null_mut()) },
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
    let mut bad_major = service;
    bad_major.abi_major = PluginAbi::MAJOR + 1;
    // SAFETY: incompatible service ABI major is validated by the callback.
    assert_eq!(
        unsafe { register_syntax_service(api.host, &bad_major) },
        ManjaStatus::ABI_MISMATCH
    );
    let mut missing_create = service;
    missing_create.create_session = None;
    // SAFETY: incomplete service vtable is validated by the callback.
    assert_eq!(
        unsafe { register_syntax_service(api.host, &missing_create) },
        ManjaStatus::INVALID_ARGUMENT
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
    assert!(entry.host_api.register_document_service.is_some());

    let mut length = 0;
    // SAFETY: api.host is live and out pointer is writable.
    assert_eq!(
        unsafe { document_length(api.host, 7, 1, &mut length) },
        ManjaStatus::INVALID_STATE
    );
    // SAFETY: null output pointer is validated by the callback.
    assert_eq!(
        unsafe { document_length(api.host, 7, 1, ptr::null_mut()) },
        ManjaStatus::INVALID_ARGUMENT
    );
    let mut buffer = [0_u8; 3];
    let mut written = 0;
    // SAFETY: api.host is live and output pointers are writable.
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
        ManjaStatus::INVALID_STATE
    );

    let mut handler = HostDocument::new(b"hello".to_vec());
    let document_service = handler.service();
    // SAFETY: null service pointer is validated by the callback.
    assert_eq!(
        unsafe { register_document_service(api.host, ptr::null()) },
        ManjaStatus::INVALID_ARGUMENT
    );
    let mut bad_document_service = document_service;
    bad_document_service.struct_size -= 4;
    // SAFETY: malformed document service vtable is validated by the callback.
    assert_eq!(
        unsafe { register_document_service(api.host, &bad_document_service) },
        ManjaStatus::ABI_MISMATCH
    );
    let mut bad_document_major = document_service;
    bad_document_major.abi_major = PluginAbi::MAJOR + 1;
    // SAFETY: incompatible document service ABI major is validated.
    assert_eq!(
        unsafe { register_document_service(api.host, &bad_document_major) },
        ManjaStatus::ABI_MISMATCH
    );
    let mut missing_length = document_service;
    missing_length.length = None;
    // SAFETY: incomplete document service vtable is validated.
    assert_eq!(
        unsafe { register_document_service(api.host, &missing_length) },
        ManjaStatus::INVALID_ARGUMENT
    );
    let mut missing_read = document_service;
    missing_read.read = None;
    // SAFETY: incomplete document service vtable is validated.
    assert_eq!(
        unsafe { register_document_service(api.host, &missing_read) },
        ManjaStatus::INVALID_ARGUMENT
    );
    let safe_api = HostApi::new(&api);
    assert_eq!(
        safe_api.register_document_service(&document_service),
        ManjaStatus::OK
    );
    assert_eq!(
        safe_api.register_document_service(&document_service),
        ManjaStatus::ALREADY_EXISTS
    );
    safe_api.destroy();
    let entry = shared
        .document_service()
        .expect("registered document service");
    assert_eq!(entry.plugin_id, "test_plugin");
    assert!(entry.is_active());
    assert!(entry.service.length.is_some());
    assert!(entry.service.read.is_some());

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
    // SAFETY: unknown document and version return service statuses.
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
        unsafe { document_read(api.host, 7, 1, 0, ptr::null_mut(), 0, &mut written) },
        ManjaStatus::OK
    );
    assert_eq!(written, 0);
    // SAFETY: invalid pointers and ranges are rejected without UB.
    assert_eq!(
        unsafe { document_read(api.host, 7, 1, 0, ptr::null_mut(), 1, &mut written) },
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
        unsafe { register_document_service(ptr::null_mut(), &document_service) },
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
    let shared = Arc::new(SharedHostState::new());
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
    let mut handler = HostDocument::new(b"hello".to_vec());
    let document_service = handler.service();
    let register_document_service = api
        .register_document_service
        .expect("register_document_service callback");
    // SAFETY: api.host is live and service vtable is borrowed for this call.
    assert_eq!(
        unsafe { register_document_service(api.host, &document_service) },
        ManjaStatus::OK
    );
    let worker_api = WorkerApi(api);

    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                let api = worker_api.api();
                for _ in 0..16 {
                    let log = api.log.expect("log callback");
                    // SAFETY: api.host remains live for the scope.
                    unsafe { log(api.host, 1, ManjaString::from_text("worker")) };
                    let document_length = api.document_length.expect("document_length callback");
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
    let register_document_service = api
        .register_document_service
        .expect("register_document_service callback");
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
    // SAFETY: callback panics inside the generated trampoline.
    assert_eq!(
        unsafe { register_document_service(api.host, ptr::null()) },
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

#[test]
fn document_service_trampoline_panics_return_internal() {
    let shared = Arc::new(SharedHostState::new());
    let context = HostContext::new("panic_doc".to_owned(), &shared);
    let api = HostContext::api_for(&context);
    let mut handler = PanickingDocumentService;
    // SAFETY: handler lives for the duration of this test.
    let service =
        unsafe { DocumentServiceGlue::<PanickingDocumentService>::with_handler(&mut handler) };
    let register = api
        .register_document_service
        .expect("register_document_service callback");
    // SAFETY: api.host is live and service vtable is borrowed for this call.
    assert_eq!(unsafe { register(api.host, &service) }, ManjaStatus::OK);
    let document_length = api.document_length.expect("document_length callback");
    let mut length = 0;
    // SAFETY: api.host is live and out pointer is writable.
    assert_eq!(
        unsafe { document_length(api.host, 7, 1, &mut length) },
        ManjaStatus::INTERNAL
    );
    let document_read = api.document_read.expect("document_read callback");
    let mut buffer = [0_u8; 2];
    let mut written = 0;
    // SAFETY: api.host is live and output pointers are writable.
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
        ManjaStatus::INTERNAL
    );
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

    fn register_document_service(&self, _service: *const ManjaDocumentServiceV1) -> i32 {
        panic!("test handler register_document_service panic");
    }
}

#[derive(Clone, Copy)]
struct WorkerApi(ManjaHostApiV1);

unsafe impl Send for WorkerApi {}

unsafe impl Sync for WorkerApi {}

impl WorkerApi {
    fn api(self) -> ManjaHostApiV1 {
        self.0
    }
}

#[test]
fn host_context_handles_dropped_shared_state_and_invalid_logs() {
    let shared = Arc::new(SharedHostState::new());
    let context = HostContext::new("orphan".to_owned(), &shared);
    assert!(context.clone_context_arc().is_some());
    assert!(context.shared_upgrade().is_some());
    let api = HostContext::api_for(&context);
    let log = api.log.expect("log callback");
    let register_language = api.register_language.expect("register_language callback");
    let register_syntax_service = api
        .register_syntax_service
        .expect("register_syntax_service callback");
    let register_document_service = api
        .register_document_service
        .expect("register_document_service callback");
    let find_language = api.find_language.expect("find_language callback");
    let document_length = api.document_length.expect("document_length callback");
    let document_read = api.document_read.expect("document_read callback");

    // SAFETY: invalid UTF-8 log message is replaced by a placeholder.
    unsafe { log(api.host, 3, ManjaString::from_bytes(&[0xff])) };
    assert_eq!(
        shared.logs(),
        vec![LogEntry {
            level: 3,
            plugin_id: Some("orphan".to_owned()),
            message: "<invalid log message>".to_owned(),
        }]
    );
    drop(shared);

    // SAFETY: live context has dead weak shared state.
    unsafe { log(api.host, 1, ManjaString::from_text("ignored")) };
    // SAFETY: callback validates dead shared state before reading descriptors.
    assert_eq!(
        unsafe { register_language(api.host, ptr::null()) },
        ManjaStatus::INVALID_STATE
    );
    // SAFETY: callback validates dead shared state before reading vtable.
    assert_eq!(
        unsafe { register_syntax_service(api.host, ptr::null()) },
        ManjaStatus::INVALID_STATE
    );
    // SAFETY: callback validates dead shared state before reading vtable.
    assert_eq!(
        unsafe { register_document_service(api.host, ptr::null()) },
        ManjaStatus::INVALID_STATE
    );
    let mut found: *const ManjaLanguageDescriptorV1 = ptr::null();
    // SAFETY: out pointer is valid and shared state is dead.
    assert_eq!(
        unsafe { find_language(api.host, ManjaString::from_text("test"), &mut found) },
        ManjaStatus::INVALID_STATE
    );
    let mut length = 0;
    // SAFETY: out pointer is valid and shared state is dead.
    assert_eq!(
        unsafe { document_length(api.host, 1, 1, &mut length) },
        ManjaStatus::INVALID_STATE
    );
    let mut buffer = [0_u8; 1];
    let mut written = 0;
    // SAFETY: pointers are valid and shared state is dead.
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
        ManjaStatus::INVALID_STATE
    );
}

#[test]
fn host_document_callbacks_map_service_errors_short_reads_and_foreign_statuses() {
    let statuses = [
        (ManjaStatus::NOT_FOUND, ManjaStatus::NOT_FOUND),
        (ManjaStatus::INVALID_ARGUMENT, ManjaStatus::INVALID_ARGUMENT),
        (ManjaStatus::UNSUPPORTED, ManjaStatus::UNSUPPORTED),
        (ManjaStatus::INTERNAL, ManjaStatus::INTERNAL),
        (ManjaStatus::PLUGIN, ManjaStatus::PLUGIN),
        (12345, ManjaStatus::INTERNAL),
    ];
    for (service_status, expected) in statuses {
        let shared = Arc::new(SharedHostState::new());
        let context = HostContext::new("errors".to_owned(), &shared);
        let api = HostContext::api_for(&context);
        let mut handler = HostDocument::new(b"hello".to_vec());
        handler.length_status = Some(service_status);
        handler.read_status = Some(service_status);
        let service = handler.service();
        let register = api
            .register_document_service
            .expect("register_document_service callback");
        // SAFETY: api.host is live and service vtable is borrowed for this call.
        assert_eq!(unsafe { register(api.host, &service) }, ManjaStatus::OK);
        let document_length = api.document_length.expect("document_length callback");
        let document_read = api.document_read.expect("document_read callback");
        let mut length = 0;
        // SAFETY: api.host is live and out pointer is writable.
        assert_eq!(
            unsafe { document_length(api.host, 7, 1, &mut length) },
            expected
        );
        let mut buffer = [0_u8; 2];
        let mut written = 99;
        // SAFETY: api.host is live and output pointers are writable.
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
            expected
        );
        assert_eq!(written, 0);
    }

    let shared = Arc::new(SharedHostState::new());
    let context = HostContext::new("short_reads".to_owned(), &shared);
    let api = HostContext::api_for(&context);
    let mut handler = HostDocument::new(b"abcdef".to_vec());
    let service = handler.service();
    let register = api
        .register_document_service
        .expect("register_document_service callback");
    // SAFETY: api.host is live and service vtable is borrowed for this call.
    assert_eq!(unsafe { register(api.host, &service) }, ManjaStatus::OK);
    let document_read = api.document_read.expect("document_read callback");
    let mut buffer = [0_u8; 4];
    let mut written = 0;
    // SAFETY: api.host is live and output pointers are writable.
    assert_eq!(
        unsafe {
            document_read(
                api.host,
                7,
                1,
                4,
                buffer.as_mut_ptr(),
                buffer.len(),
                &mut written,
            )
        },
        ManjaStatus::OK
    );
    assert_eq!(written, 2);
    assert_eq!(&buffer, b"ef\0\0");
    // SAFETY: api.host is live and offset at EOF is a valid short read.
    assert_eq!(
        unsafe {
            document_read(
                api.host,
                7,
                1,
                6,
                buffer.as_mut_ptr(),
                buffer.len(),
                &mut written,
            )
        },
        ManjaStatus::OK
    );
    assert_eq!(written, 0);
    // SAFETY: api.host is live and out-of-range offset maps from service.
    assert_eq!(
        unsafe {
            document_read(
                api.host,
                7,
                1,
                7,
                buffer.as_mut_ptr(),
                buffer.len(),
                &mut written,
            )
        },
        ManjaStatus::INVALID_ARGUMENT
    );

    handler.overreport = true;
    let mut written = 99;
    // SAFETY: api.host is live and output pointers are writable.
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
        ManjaStatus::INTERNAL
    );
    assert_eq!(written, 0);
}

#[test]
fn shared_host_state_registry_document_service_logs_and_cleanup() {
    let shared = Arc::new(SharedHostState::new());
    assert!(shared.logs().is_empty());
    assert!(shared.language_by_id("missing").is_none());
    assert!(shared.language_by_extension("missing").is_none());
    assert!(
        shared
            .language_by_path(std::path::Path::new("missing.txt"))
            .is_none()
    );
    assert!(shared.syntax_service().is_none());
    assert!(shared.document_service().is_none());
    shared.clear_logs();
    shared.cleanup_plugin("unknown");
    shared.clear_registrations();

    let context = HostContext::new("owner".to_owned(), &shared);
    let api = HostContext::api_for(&context);
    let register_language = api.register_language.expect("register_language callback");
    let register_syntax_service = api
        .register_syntax_service
        .expect("register_syntax_service callback");
    let register_document_service = api
        .register_document_service
        .expect("register_document_service callback");
    let document_length = api.document_length.expect("document_length callback");
    let log = api.log.expect("log callback");
    // SAFETY: api.host is live.
    unsafe { log(api.host, 2, ManjaString::from_text("hello")) };
    assert_eq!(shared.logs().len(), 1);
    shared.clear_logs();
    assert!(shared.logs().is_empty());

    let extensions = [ManjaString::from_text("tst")];
    let descriptor = TestAbi::language_descriptor(
        ManjaString::from_text("test"),
        ManjaString::from_text("Test"),
        &extensions,
    );
    // SAFETY: descriptor is borrowed for the call.
    assert_eq!(
        unsafe { register_language(api.host, &descriptor) },
        ManjaStatus::OK
    );
    assert_eq!(
        shared.language_by_id("test").expect("by id").display_name,
        "Test"
    );
    assert_eq!(
        shared
            .language_by_extension("tst")
            .expect("by extension")
            .id,
        "test"
    );
    assert_eq!(
        shared
            .language_by_path(std::path::Path::new("/tmp/file.tst"))
            .expect("by path")
            .id,
        "test"
    );
    assert!(shared.language_by_extension("").is_none());

    let service = TestAbi::syntax_service();
    // SAFETY: service is borrowed for the call.
    assert_eq!(
        unsafe { register_syntax_service(api.host, &service) },
        ManjaStatus::OK
    );
    let mut handler = HostDocument::new(b"data".to_vec());
    let document_service = handler.service();
    // SAFETY: document service is borrowed for the call.
    assert_eq!(
        unsafe { register_document_service(api.host, &document_service) },
        ManjaStatus::OK
    );
    let entry = shared.syntax_service().expect("service entry");
    let document_entry = shared.document_service().expect("document service entry");
    assert!(entry.is_active());
    assert!(document_entry.is_active());
    shared.cleanup_plugin("other");
    assert!(shared.language_by_id("test").is_some());
    assert!(shared.syntax_service().is_some());
    assert!(shared.document_service().is_some());
    shared.cleanup_plugin("owner");
    assert!(shared.language_by_id("test").is_none());
    assert!(shared.syntax_service().is_none());
    assert!(shared.document_service().is_none());
    assert!(!entry.is_active());
    assert!(!document_entry.is_active());
    let mut length = 0;
    // SAFETY: api.host is live and out pointer is writable.
    assert_eq!(
        unsafe { document_length(api.host, 7, 1, &mut length) },
        ManjaStatus::INVALID_STATE
    );

    // SAFETY: descriptor is borrowed for the call.
    assert_eq!(
        unsafe { register_language(api.host, &descriptor) },
        ManjaStatus::OK
    );
    // SAFETY: service is borrowed for the call.
    assert_eq!(
        unsafe { register_syntax_service(api.host, &service) },
        ManjaStatus::OK
    );
    // SAFETY: document service is borrowed for the call.
    assert_eq!(
        unsafe { register_document_service(api.host, &document_service) },
        ManjaStatus::OK
    );
    let entry = shared.syntax_service().expect("second service entry");
    let document_entry = shared
        .document_service()
        .expect("second document service entry");
    shared.clear_registrations();
    assert!(shared.language_by_id("test").is_none());
    assert!(shared.syntax_service().is_none());
    assert!(shared.document_service().is_none());
    assert!(!entry.is_active());
    assert!(!document_entry.is_active());
    // SAFETY: api.host is live; null output pointer is validated.
    assert_eq!(
        unsafe { document_length(api.host, 7, 1, ptr::null_mut()) },
        ManjaStatus::INVALID_ARGUMENT
    );
    // SAFETY: api.host is live and pointer validation precedes service lookup.
    assert_eq!(
        unsafe { document_length(api.host, 7, 1, &mut length) },
        ManjaStatus::INVALID_STATE
    );
}

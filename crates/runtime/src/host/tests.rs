use std::ffi::c_void;
use std::mem::size_of;
use std::ptr;

use abi::{ManjaByteRange, ManjaEditDeltaV1, ManjaHighlightSinkV1, ManjaSyntaxSession, PluginAbi};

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

    unsafe extern "C" fn destroy_session(_instance: *mut c_void, _session: ManjaSyntaxSession) {}
}

// SAFETY: the wrapped table points at the thread-safe HostContext kept
// alive by the test for the duration of the worker scope.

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

use worker_api::WorkerApi;
mod worker_api;
use panicking_handler::PanickingHandler;
mod panicking_handler;

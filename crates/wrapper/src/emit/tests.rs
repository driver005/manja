//! Generated Rust ABI/glue tests emitter.

use proc_macro2::TokenStream;
use quote::{format_ident, quote};

use crate::error::GeneratorError;
use crate::rust_support::RustSupport;
use crate::schema::{ConstantValue, Schema};

/// Renders `crates/abi/src/tests.rs`.
pub struct TestsEmitter<'a> {
    schema: &'a Schema,
}

impl<'a> TestsEmitter<'a> {
    /// Creates a generated-tests emitter.
    #[must_use]
    pub fn new(schema: &'a Schema) -> Self {
        Self { schema }
    }

    /// Renders the deterministic tests module and per-struct helper modules.
    pub fn render(&self) -> Result<Vec<(String, String)>, GeneratorError> {
        let root_path = self.schema.outputs.rust_tests.clone();
        let imports = quote! {
            mod descriptor_callbacks;
            mod descriptor_source;
            mod export_descriptor;
            mod test_host;
            mod test_syntax;

            use std::mem::{offset_of, size_of};
            use std::sync::atomic::Ordering;

            use crate::*;
            use descriptor_callbacks::DescriptorCallbacks;
            use descriptor_source::DescriptorSource;
            use export_descriptor::EXPORT_DESCRIPTOR;
            use test_host::TestHost;
            use test_syntax::TestSyntax;
        };
        let constants_test = self.constants_test();
        let layout_test = self.layout_test();
        let empty_test = self.empty_test();
        let static_tests = self.root_static_tests();
        let tokens = quote! {
            #imports
            #constants_test
            #layout_test
            #empty_test
            #static_tests
        };
        let mut result = vec![(root_path.clone(), RustSupport::finish(tokens)?)];
        for (module, tokens) in [
            ("descriptor_callbacks", self.descriptor_callbacks_tokens()),
            ("descriptor_source", self.descriptor_source_tokens()),
            ("export_descriptor", self.export_descriptor_tokens()),
            ("test_host", self.test_host_tokens()),
            ("test_syntax", self.test_syntax_tokens()),
        ] {
            result.push((
                RustSupport::module_path(&root_path, true, module),
                RustSupport::finish(tokens)?,
            ));
        }
        Ok(result)
    }

    fn constants_test(&self) -> TokenStream {
        let mut assertions = Vec::new();
        assertions.push(quote! {
            assert!(PluginAbi::HEADER.starts_with("// @generated"));
        });
        for constant in &self.schema.constants {
            if constant.group != "PluginAbi" {
                continue;
            }
            let name = format_ident!("{}", constant.name);
            match constant.kind.as_str() {
                "int" => {
                    let value = match &constant.value {
                        Some(ConstantValue::Int(value)) => *value,
                        _ => 0,
                    };
                    let value_tokens = RustSupport::int_tokens(value);
                    assertions.push(quote! {
                        assert_eq!(PluginAbi::#name, #value_tokens);
                    });
                    let c_name = constant.c_name.as_deref().unwrap_or_default();
                    let suffix = constant.c_suffix.as_deref().unwrap_or("");
                    if !c_name.is_empty() {
                        let expected = format!("#define {c_name} {value}{suffix}");
                        assertions.push(quote! {
                            assert!(PluginAbi::HEADER.contains(#expected));
                        });
                    }
                }
                "bytes" => {
                    let value = match &constant.value {
                        Some(ConstantValue::Str(value)) => value.clone(),
                        _ => String::new(),
                    };
                    let c_name = constant.c_name.as_deref().unwrap_or_default();
                    let mut bytes = value.as_bytes().to_vec();
                    bytes.push(0);
                    let expected_value = RustSupport::byte_string_tokens(&bytes);
                    assertions.push(quote! {
                        assert_eq!(PluginAbi::#name, #expected_value);
                    });
                    let expected =
                        format!("#define {c_name} \"{}\"", self.c_string_literal(&value));
                    assertions.push(quote! {
                        assert!(PluginAbi::HEADER.contains(#expected));
                    });
                }
                "header_text" => {
                    assertions.push(quote! {
                        assert!(!PluginAbi::HEADER.is_empty());
                    });
                }
                _ => {}
            }
        }
        for status in &self.schema.status_codes {
            let name = format_ident!("{}", status.name);
            let value = RustSupport::int_tokens(i64::from(status.value));
            let c_value = if status.value < 0 {
                format!("({})", status.value)
            } else {
                status.value.to_string()
            };
            let expected = format!("#define {} {c_value}", status.c_name);
            assertions.push(quote! {
                assert_eq!(ManjaStatus::#name, #value);
                assert!(PluginAbi::HEADER.contains(#expected));
            });
        }
        quote! {
            #[test]
            fn abi_constants_and_header_match_schema() {
                #(#assertions)*
            }
        }
    }

    fn layout_test(&self) -> TokenStream {
        let mut assertions = vec![quote! {
            assert_eq!(size_of::<ManjaString>(), 2 * size_of::<usize>());
            assert_eq!(
                size_of::<ManjaBracketPairV1>(),
                2 * size_of::<ManjaString>()
            );
            if size_of::<usize>() == 8 {
                assert_eq!(size_of::<ManjaLanguageDescriptorV1>(), 224);
                assert_eq!(size_of::<ManjaPluginDescriptorV1>(), 64);
            }
        }];
        for item in &self.schema.structs {
            let Some(first) = item.fields.first() else {
                continue;
            };
            let struct_name = format_ident!("{}", item.name);
            let first_name = format_ident!("{}", first.name);
            assertions.push(quote! {
                assert_eq!(offset_of!(#struct_name, #first_name), 0);
            });
            for pair in item.fields.windows(2) {
                let left = format_ident!("{}", pair[0].name);
                let right = format_ident!("{}", pair[1].name);
                assertions.push(quote! {
                    assert!(
                        offset_of!(#struct_name, #left) < offset_of!(#struct_name, #right)
                    );
                });
            }
            if let Some(last) = item.fields.last() {
                let last_name = format_ident!("{}", last.name);
                assertions.push(quote! {
                    assert!(
                        offset_of!(#struct_name, #last_name) < size_of::<#struct_name>()
                    );
                });
            }
        }
        quote! {
            #[test]
            fn generated_struct_layouts_preserve_field_order() {
                #(#assertions)*
            }
        }
    }

    fn empty_test(&self) -> TokenStream {
        let mut assertions = Vec::new();
        for item in &self.schema.structs {
            if !item.helpers.iter().any(|helper| helper == "empty") {
                continue;
            }
            let struct_name = format_ident!("{}", item.name);
            let grammar_assert = if item
                .fields
                .iter()
                .any(|field| field.name == "grammar_abi_version")
            {
                quote! {
                    assert_eq!(
                        value.grammar_abi_version,
                        PluginAbi::GRAMMAR_ABI_VERSION
                    );
                }
            } else {
                TokenStream::new()
            };
            assertions.push(quote! {
                {
                    let value = #struct_name::empty();
                    assert_eq!(
                        value.struct_size as usize,
                        size_of::<#struct_name>()
                    );
                    assert_eq!(value.abi_major, PluginAbi::MAJOR);
                    assert_eq!(value.abi_minor, PluginAbi::MINOR);
                    #grammar_assert
                }
            });
        }
        quote! {
            #[test]
            fn empty_descriptors_carry_current_size_and_version() {
                #(#assertions)*
            }
        }
    }

    fn c_string_literal(&self, value: &str) -> String {
        value.replace('\\', "\\\\").replace('"', "\\\"")
    }

    fn root_static_tests(&self) -> TokenStream {
        quote! {
        #[test]
        fn string_helpers_are_borrowed_and_validate_utf8() {
            let text = "rust";
            let string = ManjaString::from_text(text);
            assert_eq!(string.as_bytes(), b"rust");
            assert_eq!(string.to_str(), Some(text));
            assert!(ManjaString::empty().as_bytes().is_empty());
            assert_eq!(ManjaString::from_bytes(b"bytes").as_bytes(), b"bytes");
            assert_eq!(EMPTY_STRING.len, 0);
            assert!(EMPTY_STRING.data.is_null());
            assert_eq!(ManjaByteRange::new(2, 7).end, 7);
            let invalid = ManjaString::from_bytes(&[0xff]);
            assert_eq!(invalid.to_str(), None);
        }

        #[test]
        fn host_glue_dispatches_and_contains_panics() {
            let mut host = TestHost::new();
            let pointer = host.handler_pointer();
            // SAFETY: host lives for the duration of the test and is not moved.
            let api = unsafe { HostGlue::<TestHost>::with_handler(pointer) };
            assert_eq!(api.struct_size as usize, size_of::<ManjaHostApiV1>());
            assert_eq!(api.abi_major, PluginAbi::MAJOR);
            assert_eq!(api.abi_minor, PluginAbi::MINOR);
            assert_eq!(api.host, pointer.cast::<std::ffi::c_void>());
            assert!(api.log.is_some());
            assert!(api.register_language.is_some());
            assert!(api.register_syntax_service.is_some());
            assert!(api.find_language.is_some());
            assert!(api.document_length.is_some());
            assert!(api.document_read.is_some());

            let log = api.log.expect("log callback");
            // SAFETY: api.host points to the live TestHost above.
            unsafe { log(api.host, 3, ManjaString::from_text("hello")) };
            {
                let logs = host.logs.lock().expect("logs lock");
                assert_eq!(logs.len(), 1);
                assert_eq!(logs[0], "3:hello");
            }

            let language = ManjaLanguageDescriptorV1::empty();
            let register_language = api.register_language.expect("register_language callback");
            // SAFETY: api.host is live and language is borrowed for this call.
            let status = unsafe { register_language(api.host, &language) };
            assert_eq!(status, ManjaStatus::OK);
            assert_eq!(host.registered_languages.load(Ordering::SeqCst), 1);

            let service_value = ManjaSyntaxServiceV1 {
                struct_size: size_of::<ManjaSyntaxServiceV1>() as u32,
                abi_major: PluginAbi::MAJOR,
                abi_minor: PluginAbi::MINOR,
                instance: std::ptr::null_mut(),
                create_session: None,
                apply_edit: None,
                highlight: None,
                destroy_session: None,
            };
            let register_service = api
                .register_syntax_service
                .expect("register_syntax_service callback");
            // SAFETY: api.host is live and service_value is borrowed for this call.
            let status = unsafe { register_service(api.host, &service_value) };
            assert_eq!(status, ManjaStatus::OK);
            assert_eq!(host.registered_services.load(Ordering::SeqCst), 1);

            let find_language = api.find_language.expect("find_language callback");
            let expected_language = &host.language as *const ManjaLanguageDescriptorV1;
            let mut found = std::ptr::null();
            // SAFETY: api.host is live and found is writable for this call.
            let status = unsafe {
                find_language(
                    api.host,
                    ManjaString::from_text("test"),
                    &mut found,
                )
            };
            assert_eq!(status, ManjaStatus::OK);
            assert_eq!(found, expected_language);
            // SAFETY: api.host is live and found is writable for this call.
            let status = unsafe {
                find_language(
                    api.host,
                    ManjaString::from_text("missing"),
                    &mut found,
                )
            };
            assert_eq!(status, ManjaStatus::NOT_FOUND);

            let document_length = api.document_length.expect("document_length callback");
            let mut length = 0;
            // SAFETY: api.host is live and length is writable for this call.
            let status = unsafe { document_length(api.host, 1, 2, &mut length) };
            assert_eq!(status, ManjaStatus::OK);
            assert_eq!(length, 5);

            let document_read = api.document_read.expect("document_read callback");
            let mut buffer = [0_u8; 3];
            let mut written = 0;
            // SAFETY: api.host is live and buffer is writable for this call.
            let status = unsafe {
                document_read(api.host, 1, 2, 1, buffer.as_mut_ptr(), buffer.len(), &mut written)
            };
            assert_eq!(status, ManjaStatus::OK);
            assert_eq!(written, 3);
            assert_eq!(&buffer, b"ell");

            host.panic_document_length = true;
            let mut length = 0;
            // SAFETY: api.host is live and length is writable for this call.
            let status = unsafe { document_length(api.host, 1, 2, &mut length) };
            assert_eq!(status, ManjaStatus::INTERNAL);
            host.panic_document_length = false;

            host.panic_log = true;
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                // SAFETY: api.host points to the live TestHost above.
                unsafe { log(api.host, 1, ManjaString::from_text("boom")) };
            }));
            assert!(result.is_ok());

            let mut length = 0;
            // SAFETY: null context is explicitly rejected by generated trampolines.
            let status = unsafe { document_length(std::ptr::null_mut(), 1, 2, &mut length) };
            assert_eq!(status, ManjaStatus::INVALID_ARGUMENT);
            // SAFETY: null context is guarded and ignored for void callbacks.
            unsafe { log(std::ptr::null_mut(), 1, ManjaString::empty()) };
        }

        #[test]
        fn syntax_service_glue_dispatches_and_contains_panics() {
            let mut syntax = TestSyntax::new();
            let pointer = syntax.handler_pointer();
            // SAFETY: syntax lives for the duration of the test and is not moved.
            let service = unsafe { SyntaxServiceGlue::<TestSyntax>::with_handler(pointer) };
            assert_eq!(
                service.struct_size as usize,
                size_of::<ManjaSyntaxServiceV1>()
            );
            assert_eq!(service.abi_major, PluginAbi::MAJOR);
            assert_eq!(service.abi_minor, PluginAbi::MINOR);
            assert_eq!(service.instance, pointer.cast::<std::ffi::c_void>());
            assert!(service.create_session.is_some());
            assert!(service.apply_edit.is_some());
            assert!(service.highlight.is_some());
            assert!(service.destroy_session.is_some());

            let host = ManjaHostApiV1 {
                struct_size: size_of::<ManjaHostApiV1>() as u32,
                abi_major: PluginAbi::MAJOR,
                abi_minor: PluginAbi::MINOR,
                host: std::ptr::null_mut(),
                log: None,
                register_language: None,
                register_syntax_service: None,
                find_language: None,
                document_length: None,
                document_read: None,
            };
            let create_session = service.create_session.expect("create_session callback");
            let mut session = 0;
            // SAFETY: service.instance points to the live TestSyntax above.
            let status = unsafe {
                create_session(
                    service.instance,
                    &host,
                    ManjaString::from_text("rust"),
                    7,
                    2,
                    &mut session,
                )
            };
            assert_eq!(status, ManjaStatus::OK);
            assert_eq!(session, 99);

            let delta = ManjaEditDeltaV1 {
                version: 3,
                start_byte: 1,
                old_end_byte: 1,
                new_end_byte: 2,
            };
            let apply_edit = service.apply_edit.expect("apply_edit callback");
            // SAFETY: service.instance is live and delta is borrowed for this call.
            let status = unsafe { apply_edit(service.instance, session, 7, &delta) };
            assert_eq!(status, ManjaStatus::OK);

            let sink = ManjaHighlightSinkV1 {
                struct_size: size_of::<ManjaHighlightSinkV1>() as u32,
                user_data: std::ptr::null_mut(),
                emit: None,
            };
            let highlight = service.highlight.expect("highlight callback");
            // SAFETY: service.instance is live and sink is borrowed for this call.
            let status = unsafe {
                highlight(
                    service.instance,
                    session,
                    7,
                    2,
                    ManjaByteRange::new(0, 4),
                    &sink,
                )
            };
            assert_eq!(status, ManjaStatus::OK);

            let destroy_session = service.destroy_session.expect("destroy_session callback");
            // SAFETY: service.instance is live and session belongs to the handler.
            unsafe { destroy_session(service.instance, session) };
            assert_eq!(syntax.create_calls.load(Ordering::SeqCst), 1);
            assert_eq!(syntax.apply_calls.load(Ordering::SeqCst), 1);
            assert_eq!(syntax.highlight_calls.load(Ordering::SeqCst), 1);
            assert_eq!(syntax.destroy_calls.load(Ordering::SeqCst), 1);

            let mut panicking = TestSyntax::new();
            panicking.panic_create = true;
            // SAFETY: panicking lives for the duration of this test block.
            let panicking_service =
                unsafe { SyntaxServiceGlue::<TestSyntax>::with_handler(panicking.handler_pointer()) };
            let mut session = 0;
            let status = unsafe {
                panicking_service
                    .create_session
                    .expect("create_session callback")(
                    panicking_service.instance,
                    &host,
                    ManjaString::from_text("rust"),
                    7,
                    2,
                    &mut session,
                )
            };
            assert_eq!(status, ManjaStatus::INTERNAL);
            panicking.panic_create = false;
            panicking.panic_destroy = true;
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                // SAFETY: panicking_service.instance points to the live panicking test.
                unsafe {
                    panicking_service
                        .destroy_session
                        .expect("destroy_session callback")(panicking_service.instance, 99);
                }
            }));
            assert!(result.is_ok());
            assert_eq!(panicking.destroy_calls.load(Ordering::SeqCst), 1);

            let status = unsafe {
                panicking_service
                    .create_session
                    .expect("create_session callback")(
                    std::ptr::null_mut(),
                    &host,
                    ManjaString::from_text("rust"),
                    7,
                    2,
                    &mut session,
                )
            };
            assert_eq!(status, ManjaStatus::INVALID_ARGUMENT);
            // SAFETY: null context is guarded and ignored for void callbacks.
            unsafe {
                panicking_service
                    .destroy_session
                    .expect("destroy_session callback")(std::ptr::null_mut(), 99);
            }
        }

        #[test]
        fn plugin_descriptor_new_builds_descriptor() {
            let descriptor = ManjaPluginDescriptorV1::new(
                ManjaString::from_text("demo.plugin"),
                ManjaString::from_text("1.2.3"),
                Some(DescriptorCallbacks::activate),
                Some(DescriptorCallbacks::deactivate),
            );
            assert_eq!(descriptor.struct_size as usize, size_of::<ManjaPluginDescriptorV1>());
            assert_eq!(descriptor.abi_major, PluginAbi::MAJOR);
            assert_eq!(descriptor.abi_minor, PluginAbi::MINOR);
            assert_eq!(descriptor.plugin_id.to_str(), Some("demo.plugin"));
            assert_eq!(descriptor.version.to_str(), Some("1.2.3"));
            assert!(descriptor.activate.is_some());
            assert!(descriptor.deactivate.is_some());
        }

        crate::export_plugin_descriptor!(DescriptorSource::descriptor);

        #[test]
        fn export_plugin_descriptor_macro_forwards_symbol() {
            // SAFETY: the generated export returns a pointer to a static descriptor.
            let pointer = unsafe { manja_plugin_descriptor_v1() };
            assert_eq!(pointer, &EXPORT_DESCRIPTOR.0 as *const _);
        }
        }
    }

    fn test_host_tokens(&self) -> TokenStream {
        let struct_keyword = syn::token::Struct::default();
        quote! {
            #[allow(unused_imports)]
            use super::*;
            use std::sync::Mutex;
            use std::sync::atomic::{AtomicUsize, Ordering};
        pub(super) #struct_keyword TestHost {
            pub(super) logs: Mutex<Vec<String>>,
            pub(super) language: ManjaLanguageDescriptorV1,
            pub(super) document: Vec<u8>,
            pub(super) registered_languages: AtomicUsize,
            pub(super) registered_services: AtomicUsize,
            pub(super) panic_log: bool,
            pub(super) panic_document_length: bool,
        }

        impl TestHost {
            pub(super) fn new() -> Self {
                let mut language = ManjaLanguageDescriptorV1::empty();
                language.id = ManjaString::from_text("test");
                Self {
                    logs: Mutex::new(Vec::new()),
                    language,
                    document: b"hello".to_vec(),
                    registered_languages: AtomicUsize::new(0),
                    registered_services: AtomicUsize::new(0),
                    panic_log: false,
                    panic_document_length: false,
                }
            }

            pub(super) fn handler_pointer(&mut self) -> *mut Self {
                self as *mut Self
            }
        }

        impl HostHandler for TestHost {
            fn log(&self, level: i32, message: ManjaString) {
                if self.panic_log {
                    panic!("test log panic");
                }
                let message = message.to_str().unwrap_or("<invalid>").to_owned();
                self.logs
                    .lock()
                    .expect("logs lock")
                    .push(format!("{level}:{message}"));
            }

            fn register_language(&self, language: *const ManjaLanguageDescriptorV1) -> i32 {
                if language.is_null() {
                    return ManjaStatus::INVALID_ARGUMENT;
                }
                self.registered_languages.fetch_add(1, Ordering::SeqCst);
                ManjaStatus::OK
            }

            fn register_syntax_service(&self, service: *const ManjaSyntaxServiceV1) -> i32 {
                if service.is_null() {
                    return ManjaStatus::INVALID_ARGUMENT;
                }
                self.registered_services.fetch_add(1, Ordering::SeqCst);
                ManjaStatus::OK
            }

            fn find_language(
                &self,
                language_id: ManjaString,
                out_language: *mut *const ManjaLanguageDescriptorV1,
            ) -> i32 {
                if language_id.as_bytes() != b"test".as_slice() {
                    return ManjaStatus::NOT_FOUND;
                }
                if out_language.is_null() {
                    return ManjaStatus::INVALID_ARGUMENT;
                }
                // SAFETY: out_language is non-null and writable for this callback.
                unsafe { out_language.write(&self.language) };
                ManjaStatus::OK
            }

            fn document_length(&self, _document: u64, _version: u64, out_length: *mut u64) -> i32 {
                if self.panic_document_length {
                    panic!("test document length panic");
                }
                if out_length.is_null() {
                    return ManjaStatus::INVALID_ARGUMENT;
                }
                // SAFETY: out_length is non-null and writable for this callback.
                unsafe { out_length.write(self.document.len() as u64) };
                ManjaStatus::OK
            }

            fn document_read(
                &self,
                _document: u64,
                _version: u64,
                offset: u64,
                buffer: *mut u8,
                capacity: usize,
                out_written: *mut usize,
            ) -> i32 {
                if out_written.is_null() || (capacity > 0 && buffer.is_null()) {
                    return ManjaStatus::INVALID_ARGUMENT;
                }
                let Ok(offset) = usize::try_from(offset) else {
                    return ManjaStatus::INVALID_ARGUMENT;
                };
                if offset > self.document.len() {
                    return ManjaStatus::INVALID_ARGUMENT;
                }
                let available = &self.document[offset..];
                let count = available.len().min(capacity);
                if count > 0 {
                    // SAFETY: buffer is valid for capacity bytes per the ABI contract.
                    unsafe { std::ptr::copy_nonoverlapping(available.as_ptr(), buffer, count) };
                }
                // SAFETY: out_written is non-null and writable for this callback.
                unsafe { out_written.write(count) };
                ManjaStatus::OK
            }
        }
        }
    }

    fn test_syntax_tokens(&self) -> TokenStream {
        let struct_keyword = syn::token::Struct::default();
        quote! {
            #[allow(unused_imports)]
            use super::*;
            use std::sync::atomic::{AtomicUsize, Ordering};
        pub(super) #struct_keyword TestSyntax {
            pub(super) create_calls: AtomicUsize,
            pub(super) apply_calls: AtomicUsize,
            pub(super) highlight_calls: AtomicUsize,
            pub(super) destroy_calls: AtomicUsize,
            pub(super) panic_create: bool,
            pub(super) panic_destroy: bool,
        }

        impl TestSyntax {
            pub(super) fn new() -> Self {
                Self {
                    create_calls: AtomicUsize::new(0),
                    apply_calls: AtomicUsize::new(0),
                    highlight_calls: AtomicUsize::new(0),
                    destroy_calls: AtomicUsize::new(0),
                    panic_create: false,
                    panic_destroy: false,
                }
            }

            pub(super) fn handler_pointer(&mut self) -> *mut Self {
                self as *mut Self
            }
        }

        impl SyntaxServiceHandler for TestSyntax {
            fn create_session(
                &self,
                host: *const ManjaHostApiV1,
                language_id: ManjaString,
                document: u64,
                version: u64,
                out_session: *mut ManjaSyntaxSession,
            ) -> i32 {
                self.create_calls.fetch_add(1, Ordering::SeqCst);
                if self.panic_create {
                    panic!("test create_session panic");
                }
                if host.is_null() || out_session.is_null() {
                    return ManjaStatus::INVALID_ARGUMENT;
                }
                if language_id.as_bytes() != b"rust".as_slice() {
                    return ManjaStatus::NOT_FOUND;
                }
                if document != 7 || version != 2 {
                    return ManjaStatus::INVALID_ARGUMENT;
                }
                // SAFETY: out_session is non-null and writable for this callback.
                unsafe { out_session.write(99) };
                ManjaStatus::OK
            }

            fn apply_edit(
                &self,
                session: ManjaSyntaxSession,
                document: u64,
                delta: *const ManjaEditDeltaV1,
            ) -> i32 {
                self.apply_calls.fetch_add(1, Ordering::SeqCst);
                if delta.is_null() || session != 99 || document != 7 {
                    return ManjaStatus::INVALID_ARGUMENT;
                }
                // SAFETY: delta is non-null and borrowed for the duration of the call.
                let delta = unsafe { &*delta };
                if delta.version != 3
                    || delta.start_byte != 1
                    || delta.old_end_byte != 1
                    || delta.new_end_byte != 2
                {
                    return ManjaStatus::INVALID_ARGUMENT;
                }
                ManjaStatus::OK
            }

            fn highlight(
                &self,
                session: ManjaSyntaxSession,
                document: u64,
                version: u64,
                range: ManjaByteRange,
                sink: *const ManjaHighlightSinkV1,
            ) -> i32 {
                self.highlight_calls.fetch_add(1, Ordering::SeqCst);
                if sink.is_null()
                    || session != 99
                    || document != 7
                    || version != 2
                    || range.start != 0
                    || range.end != 4
                {
                    return ManjaStatus::INVALID_ARGUMENT;
                }
                ManjaStatus::OK
            }

            fn destroy_session(&self, session: ManjaSyntaxSession) {
                self.destroy_calls.fetch_add(1, Ordering::SeqCst);
                if self.panic_destroy {
                    panic!("test destroy_session panic");
                }
                assert_eq!(session, 99);
            }
        }
        }
    }

    fn descriptor_callbacks_tokens(&self) -> TokenStream {
        let struct_keyword = syn::token::Struct::default();
        quote! {
            #[allow(unused_imports)]
            use super::*;
        pub(super) #struct_keyword DescriptorCallbacks;

        impl DescriptorCallbacks {
            pub(super) unsafe extern "C" fn activate(_host: *const ManjaHostApiV1) -> i32 {
                ManjaStatus::OK
            }

            pub(super) unsafe extern "C" fn deactivate() -> i32 {
                ManjaStatus::OK
            }
        }
        }
    }

    fn export_descriptor_tokens(&self) -> TokenStream {
        let struct_keyword = syn::token::Struct::default();
        quote! {
            #[allow(unused_imports)]
            use super::*;
        pub(super) #struct_keyword ExportDescriptor(pub(super) ManjaPluginDescriptorV1);

        // SAFETY: the descriptor is immutable and only contains static pointers.
        unsafe impl Sync for ExportDescriptor {}

        pub(super) static EXPORT_DESCRIPTOR: ExportDescriptor =
            ExportDescriptor(ManjaPluginDescriptorV1::empty());
        }
    }

    fn descriptor_source_tokens(&self) -> TokenStream {
        let struct_keyword = syn::token::Struct::default();
        quote! {
            #[allow(unused_imports)]
            use super::*;
        pub(super) #struct_keyword DescriptorSource;

        impl DescriptorSource {
            pub(super) fn descriptor() -> &'static ManjaPluginDescriptorV1 {
                &EXPORT_DESCRIPTOR.0
            }
        }
        }
    }
}

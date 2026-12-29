//! Generated Rust ABI integration tests emitter.

use std::path::Path;

use proc_macro2::TokenStream;
use quote::{format_ident, quote};

use crate::error::GeneratorError;
use crate::schema::{AbiType, Schema};
use crate::support::RustSupport;
use crate::types::ConstantValue;

/// Renders the generated integration test contract and its helper modules.
pub struct ContractEmitter<'a> {
    schema: &'a Schema,
}

impl<'a> ContractEmitter<'a> {
    /// Creates a generated-tests emitter.
    #[must_use]
    pub fn new(schema: &'a Schema) -> Self {
        Self { schema }
    }

    /// Consumes the emitter; it only borrows the schema and owns no external resources.
    #[allow(dead_code)]
    pub fn destroy(self) {}

    /// Renders the deterministic tests contract and per-struct helper modules.
    pub fn render(&self) -> Result<Vec<(String, String)>, GeneratorError> {
        let root_path = self.schema.outputs.rust_tests.clone();
        let callbacks_path = self.module_attr(&root_path, "callbacks");
        let source_path = self.module_attr(&root_path, "source");
        let host_path = self.module_attr(&root_path, "host");
        let syntax_path = self.module_attr(&root_path, "syntax");
        let document_path = self.module_attr(&root_path, "document");
        let language_path = self.module_attr(&root_path, "language");
        let traits_path = self.module_attr(&root_path, "traits");
        let convert_path = self.module_attr(&root_path, "convert");
        let service_path = self.module_attr(&root_path, "service");
        let imports = quote! {
            #[path = #callbacks_path]
            mod callbacks;
            #[path = #source_path]
            mod source;
            #[path = #host_path]
            mod host;
            #[path = #syntax_path]
            mod syntax;
            #[path = #document_path]
            mod document;
            #[path = #language_path]
            mod language;
            #[path = #traits_path]
            mod traits;
            #[path = #convert_path]
            mod convert;
            #[path = #service_path]
            mod service;

            use std::mem::{offset_of, size_of};
            use std::sync::atomic::Ordering;

            use abi::*;
            use callbacks::DescriptorCallbacks;
            use document::TestDocument;
            use host::TestHost;
            use language::TestLanguage;
            use source::DescriptorSource;
            use syntax::TestSyntax;
            use traits::DeriveChecks;

            static EXPORT_DESCRIPTOR: ExportDescriptor =
                ExportDescriptor(ManjaPluginDescriptorV1::empty());
        };
        let export_descriptor = self.export_descriptor_tokens();
        let constants_test = self.constants_test();
        let layout_test = self.layout_test();
        let derive_test = self.derive_test();
        let empty_test = self.empty_test()?;
        let static_tests = self.root_static_tests();
        let tokens = quote! {
            #imports
            #export_descriptor
            #constants_test
            #layout_test
            #derive_test
            #empty_test
            #static_tests
        };
        let mut result = vec![(root_path.clone(), RustSupport::finish(tokens)?)];
        for (module, tokens) in [
            ("callbacks", self.descriptor_callbacks_tokens()),
            ("source", self.descriptor_source_tokens()),
            ("host", self.test_host_tokens()),
            ("syntax", self.test_syntax_tokens()),
            ("document", self.test_document_tokens()),
            ("language", self.test_language_tokens()),
            ("traits", self.derive_checks_tokens()),
            ("convert", self.conversion_tests_tokens()),
            ("service", self.service_tests_tokens()),
        ] {
            result.push((
                RustSupport::module_path(&root_path, true, module),
                RustSupport::finish(tokens)?,
            ));
        }
        Ok(result)
    }

    fn module_attr(&self, root_path: &str, module: &str) -> String {
        let stem = Path::new(root_path)
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("tests");
        format!("{stem}/{module}.rs")
    }

    fn constants_test(&self) -> TokenStream {
        let mut assertions = Vec::new();
        assertions.push(quote! {
            assert!(PluginAbi::HEADER.starts_with("// @generated"));
            assert_eq!(MAX_STRING_BYTES, 16 * 1024 * 1024);
            assert_eq!(MAX_ARRAY_ITEMS, 65_536);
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
            # [test]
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
            # [test]
            fn generated_struct_layouts_preserve_field_order() {
                #(#assertions)*
            }
        }
    }

    fn derive_test(&self) -> TokenStream {
        let mut assertions = Vec::new();
        for item in &self.schema.structs {
            let struct_name = format_ident!("{}", item.name);
            let mut checks = Vec::new();
            for derive in &item.rust_derives {
                match derive.as_str() {
                    "Clone" => checks.push(quote! { DeriveChecks::clone::<#struct_name>(); }),
                    "Copy" => checks.push(quote! { DeriveChecks::copy::<#struct_name>(); }),
                    "Debug" => checks.push(quote! { DeriveChecks::debug::<#struct_name>(); }),
                    "Default" => {
                        checks.push(quote! { DeriveChecks::default::<#struct_name>(); });
                    }
                    "Eq" => checks.push(quote! { DeriveChecks::eq::<#struct_name>(); }),
                    "PartialEq" => {
                        checks.push(quote! { DeriveChecks::partial_eq::<#struct_name>(); });
                    }
                    _ => {}
                }
            }
            if !checks.is_empty() {
                assertions.push(quote! {
                    #(#checks)*
                });
            }
        }
        quote! {
            # [test]
            fn generated_struct_derives_match_schema() {
                #(#assertions)*
            }
        }
    }

    fn empty_test(&self) -> Result<TokenStream, GeneratorError> {
        let mut assertions = Vec::new();
        for item in &self.schema.structs {
            if !item.helpers.iter().any(|helper| helper == "empty") {
                continue;
            }
            let struct_name = format_ident!("{}", item.name);
            let mut field_assertions = Vec::new();
            for field in &item.fields {
                let field_name = format_ident!("{}", field.name);
                let assertion = match field.name.as_str() {
                    "struct_size" => quote! {
                        assert_eq!(value.#field_name as usize, size_of::<#struct_name>());
                    },
                    "abi_major" => quote! {
                        assert_eq!(value.#field_name, PluginAbi::MAJOR);
                    },
                    "abi_minor" => quote! {
                        assert_eq!(value.#field_name, PluginAbi::MINOR);
                    },
                    "grammar_abi_version" => quote! {
                        assert_eq!(value.#field_name, PluginAbi::GRAMMAR_ABI_VERSION);
                    },
                    _ => match AbiType::parse(&field.abi_type)? {
                        AbiType::Pointer { .. } => quote! {
                            assert!(value.#field_name.is_null());
                        },
                        AbiType::Named(name) if name == "ManjaString" => quote! {
                            assert!(value.#field_name.data.is_null());
                            assert_eq!(value.#field_name.len, 0);
                        },
                        AbiType::Named(name) if self.schema.find_callback(&name).is_some() => {
                            quote! {
                                assert!(value.#field_name.is_none());
                            }
                        }
                        AbiType::Scalar(_) => quote! {
                            assert_eq!(value.#field_name, 0);
                        },
                        other => {
                            return Err(GeneratorError::schema(format!(
                                "struct {} field `{}` has no empty assertion: {other:?}",
                                item.name, field.name
                            )));
                        }
                    },
                };
                field_assertions.push(assertion);
            }
            assertions.push(quote! {
                {
                    let value = #struct_name::empty();
                    #(#field_assertions)*
                }
            });
        }
        Ok(quote! {
            # [test]
            fn empty_descriptors_carry_current_size_and_version() {
                #(#assertions)*
            }
        })
    }

    fn c_string_literal(&self, value: &str) -> String {
        value.replace('\\', "\\\\").replace('"', "\\\"")
    }

    fn root_static_tests(&self) -> TokenStream {
        quote! {
        # [test]
        fn manja_string_helpers_are_borrowed_and_validate_utf8() {
            let text = "rust";
            let string = ManjaString::from_text(text);
            assert_eq!(string.as_bytes(), b"rust");
            assert_eq!(string.to_str(), Some(text));
            assert_eq!(string.len, 4);
            assert_eq!(string.data, text.as_ptr().cast::<std::ffi::c_char>());

            let empty = ManjaString::empty();
            assert!(empty.data.is_null());
            assert_eq!(empty.len, 0);
            assert!(empty.as_bytes().is_empty());
            assert_eq!(empty.to_str(), Some(""));

            let from_bytes = ManjaString::from_bytes(b"bytes");
            assert_eq!(from_bytes.as_bytes(), b"bytes");
            assert_eq!(from_bytes.to_str(), Some("bytes"));
            let empty_bytes = ManjaString::from_bytes(&[]);
            assert!(empty_bytes.as_bytes().is_empty());
            assert_eq!(empty_bytes.to_str(), Some(""));

            assert!(EMPTY_STRING.data.is_null());
            assert_eq!(EMPTY_STRING.len, 0);
            assert!(EMPTY_STRING.as_bytes().is_empty());
            assert_eq!(EMPTY_STRING.to_str(), Some(""));

            let null_nonzero = ManjaString {
                data: std::ptr::null(),
                len: 5,
            };
            assert!(null_nonzero.as_bytes().is_empty());
            assert_eq!(null_nonzero.to_str(), Some(""));

            let invalid = ManjaString::from_bytes(&[0xff]);
            assert_eq!(invalid.as_bytes(), &[0xff]);
            assert_eq!(invalid.to_str(), None);
        }

        # [test]
        fn manja_byte_range_new_sets_bounds() {
            let range = ManjaByteRange::new(2, 7);
            assert_eq!(range.start, 2);
            assert_eq!(range.end, 7);
            let collapsed = ManjaByteRange::new(3, 3);
            assert_eq!(collapsed.start, 3);
            assert_eq!(collapsed.end, 3);
            assert_eq!(ManjaByteRange::default(), ManjaByteRange::new(0, 0));
            assert_eq!(
                format!("{range:?}"),
                "ManjaByteRange { start: 2, end: 7 }"
            );
        }

        # [test]
        fn manja_language_descriptor_empty_initializes_fields() {
            let value = ManjaLanguageDescriptorV1::empty();
            assert_eq!(value.struct_size as usize, size_of::<ManjaLanguageDescriptorV1>());
            assert_eq!(value.abi_major, PluginAbi::MAJOR);
            assert_eq!(value.abi_minor, PluginAbi::MINOR);
            assert_eq!(value.grammar_abi_version, PluginAbi::GRAMMAR_ABI_VERSION);
            for string in [
                value.id,
                value.display_name,
                value.line_comment,
                value.block_comment_start,
                value.block_comment_end,
                value.highlights_query,
                value.injections_query,
                value.locals_query,
                value.tags_query,
            ] {
                assert!(string.data.is_null());
                assert_eq!(string.len, 0);
            }
            assert!(value.extensions.is_null());
            assert_eq!(value.extension_count, 0);
            assert!(value.filenames.is_null());
            assert_eq!(value.filename_count, 0);
            assert!(value.brackets.is_null());
            assert_eq!(value.bracket_count, 0);
            assert!(value.get_grammar.is_none());
        }

        # [test]
        fn manja_plugin_descriptor_empty_and_new_initialize_fields() {
            let empty = ManjaPluginDescriptorV1::empty();
            assert_eq!(empty.struct_size as usize, size_of::<ManjaPluginDescriptorV1>());
            assert_eq!(empty.abi_major, PluginAbi::MAJOR);
            assert_eq!(empty.abi_minor, PluginAbi::MINOR);
            assert!(empty.plugin_id.data.is_null());
            assert_eq!(empty.plugin_id.len, 0);
            assert!(empty.version.data.is_null());
            assert_eq!(empty.version.len, 0);
            assert!(empty.activate.is_none());
            assert!(empty.deactivate.is_none());

            let descriptor = ManjaPluginDescriptorV1::new(
                ManjaString::from_text("demo.plugin"),
                ManjaString::from_text("1.2.3"),
                Some(DescriptorCallbacks::activate),
                Some(DescriptorCallbacks::deactivate),
            );
            assert_eq!(
                descriptor.struct_size as usize,
                size_of::<ManjaPluginDescriptorV1>()
            );
            assert_eq!(descriptor.abi_major, PluginAbi::MAJOR);
            assert_eq!(descriptor.abi_minor, PluginAbi::MINOR);
            assert_eq!(descriptor.plugin_id.to_str(), Some("demo.plugin"));
            assert_eq!(descriptor.version.to_str(), Some("1.2.3"));
            assert!(descriptor.activate.is_some());
            assert!(descriptor.deactivate.is_some());

            let bare = ManjaPluginDescriptorV1::new(
                ManjaString::empty(),
                ManjaString::empty(),
                None,
                None,
            );
            assert!(bare.plugin_id.data.is_null());
            assert_eq!(bare.plugin_id.len, 0);
            assert!(bare.version.data.is_null());
            assert_eq!(bare.version.len, 0);
            assert!(bare.activate.is_none());
            assert!(bare.deactivate.is_none());
        }

        # [test]
        fn host_glue_dispatches_all_callbacks_and_contains_panics() {
            let mut host = TestHost::new();
            let pointer = host.handler_pointer();
            // SAFETY: host lives for the duration of the test and is not moved.
            let api = unsafe { HostGlue::<TestHost>::with_handler(pointer) };
            assert_eq!(api.struct_size as usize, size_of::<ManjaHostApiV1>());
            assert_eq!(api.abi_major, PluginAbi::MAJOR);
            assert_eq!(api.abi_minor, PluginAbi::MINOR);
            assert_eq!(api.host, pointer.cast::<std::ffi::c_void>());
            assert!(api.log.is_some());
            assert!(api.register_syntax_service.is_some());
            assert!(api.document_length.is_some());
            assert!(api.document_read.is_some());
            assert!(api.register_document_service.is_some());
            assert!(api.register_language_service.is_some());

            // SAFETY: host lives for the duration of the test and is not moved.
            let built = unsafe { HostGlue::<TestHost>::build(pointer.cast::<std::ffi::c_void>()) };
            assert_eq!(built.host, api.host);
            assert!(built.log.is_some());

            let log = api.log.expect("log callback");
            // SAFETY: api.host points to the live TestHost above.
            unsafe { log(api.host, 3, ManjaString::from_text("hello")) };
            {
                let logs = host.logs.lock().expect("logs lock");
                assert_eq!(logs.len(), 1);
                assert_eq!(logs[0], "3:hello");
            }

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
            assert_eq!(
                unsafe { register_service(api.host, &service_value) },
                ManjaStatus::OK
            );
            assert_eq!(host.registered_services.load(Ordering::SeqCst), 1);
            // SAFETY: null vtable is explicitly rejected by the handler.
            assert_eq!(
                unsafe { register_service(api.host, std::ptr::null()) },
                ManjaStatus::INVALID_ARGUMENT
            );
            assert_eq!(host.registered_services.load(Ordering::SeqCst), 1);

            let document_service_value = ManjaDocumentServiceV1 {
                struct_size: size_of::<ManjaDocumentServiceV1>() as u32,
                abi_major: PluginAbi::MAJOR,
                abi_minor: PluginAbi::MINOR,
                instance: std::ptr::null_mut(),
                length: None,
                read: None,
            };
            let register_document_service = api
                .register_document_service
                .expect("register_document_service callback");
            // SAFETY: api.host is live and service_value is borrowed for this call.
            assert_eq!(
                unsafe { register_document_service(api.host, &document_service_value) },
                ManjaStatus::OK
            );
            assert_eq!(host.registered_document_services.load(Ordering::SeqCst), 1);
            // SAFETY: null vtable is explicitly rejected by the handler.
            assert_eq!(
                unsafe { register_document_service(api.host, std::ptr::null()) },
                ManjaStatus::INVALID_ARGUMENT
            );
            assert_eq!(host.registered_document_services.load(Ordering::SeqCst), 1);

            let language_service_value = ManjaLanguageServiceV1 {
                struct_size: size_of::<ManjaLanguageServiceV1>() as u32,
                abi_major: PluginAbi::MAJOR,
                abi_minor: PluginAbi::MINOR,
                instance: std::ptr::null_mut(),
                descriptor: None,
            };
            let register_language_service = api
                .register_language_service
                .expect("register_language_service callback");
            // SAFETY: api.host is live and language_service_value is borrowed for this call.
            assert_eq!(
                unsafe { register_language_service(api.host, &language_service_value) },
                ManjaStatus::OK
            );
            assert_eq!(host.registered_language_services.load(Ordering::SeqCst), 1);
            // SAFETY: null vtable is explicitly rejected by the handler.
            assert_eq!(
                unsafe { register_language_service(api.host, std::ptr::null()) },
                ManjaStatus::INVALID_ARGUMENT
            );
            assert_eq!(host.registered_language_services.load(Ordering::SeqCst), 1);

            let document_length = api.document_length.expect("document_length callback");
            let mut length = 0_u64;
            // SAFETY: api.host is live and length is writable for this call.
            assert_eq!(
                unsafe { document_length(api.host, 1, 2, &mut length) },
                ManjaStatus::OK
            );
            assert_eq!(length, 5);
            // SAFETY: null output pointer is explicitly rejected by the handler.
            assert_eq!(
                unsafe { document_length(api.host, 1, 2, std::ptr::null_mut()) },
                ManjaStatus::INVALID_ARGUMENT
            );

            let document_read = api.document_read.expect("document_read callback");
            let mut buffer = [0_u8; 3];
            let mut written = 0_usize;
            // SAFETY: api.host is live and buffer is writable for this call.
            assert_eq!(
                unsafe {
                    document_read(
                        api.host,
                        1,
                        2,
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
            // SAFETY: api.host is live and buffer is writable for this call.
            assert_eq!(
                unsafe {
                    document_read(
                        api.host,
                        1,
                        2,
                        99,
                        buffer.as_mut_ptr(),
                        buffer.len(),
                        &mut written,
                    )
                },
                ManjaStatus::INVALID_ARGUMENT
            );
            // SAFETY: null output pointer is explicitly rejected by the handler.
            assert_eq!(
                unsafe {
                    document_read(
                        api.host,
                        1,
                        2,
                        0,
                        buffer.as_mut_ptr(),
                        buffer.len(),
                        std::ptr::null_mut(),
                    )
                },
                ManjaStatus::INVALID_ARGUMENT
            );

            // SAFETY: null context is explicitly rejected by i32 trampolines.
            assert_eq!(
                unsafe { register_service(std::ptr::null_mut(), &service_value) },
                ManjaStatus::INVALID_ARGUMENT
            );
            assert_eq!(
                unsafe { register_document_service(std::ptr::null_mut(), &document_service_value) },
                ManjaStatus::INVALID_ARGUMENT
            );
            assert_eq!(
                unsafe { register_language_service(std::ptr::null_mut(), &language_service_value) },
                ManjaStatus::INVALID_ARGUMENT
            );
            let mut length = 0_u64;
            assert_eq!(
                unsafe { document_length(std::ptr::null_mut(), 1, 2, &mut length) },
                ManjaStatus::INVALID_ARGUMENT
            );
            let mut buffer = [0_u8; 3];
            let mut written = 0_usize;
            assert_eq!(
                unsafe {
                    document_read(
                        std::ptr::null_mut(),
                        1,
                        2,
                        0,
                        buffer.as_mut_ptr(),
                        buffer.len(),
                        &mut written,
                    )
                },
                ManjaStatus::INVALID_ARGUMENT
            );
            // SAFETY: null context is guarded and ignored for void callbacks.
            unsafe { log(std::ptr::null_mut(), 1, ManjaString::empty()) };
            assert_eq!(host.logs.lock().expect("logs lock").len(), 1);

            host.panic_log = true;
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                // SAFETY: api.host points to the live TestHost above.
                unsafe { log(api.host, 1, ManjaString::from_text("boom")) };
            }));
            assert!(result.is_ok());
            host.panic_log = false;

            host.panic_register_syntax_service = true;
            // SAFETY: api.host is live and service_value is borrowed for this call.
            assert_eq!(
                unsafe { register_service(api.host, &service_value) },
                ManjaStatus::INTERNAL
            );
            host.panic_register_syntax_service = false;

            host.panic_register_document_service = true;
            // SAFETY: api.host is live and service_value is borrowed for this call.
            assert_eq!(
                unsafe { register_document_service(api.host, &document_service_value) },
                ManjaStatus::INTERNAL
            );
            host.panic_register_document_service = false;

            host.panic_register_language_service = true;
            // SAFETY: api.host is live and language_service_value is borrowed for this call.
            assert_eq!(
                unsafe { register_language_service(api.host, &language_service_value) },
                ManjaStatus::INTERNAL
            );
            host.panic_register_language_service = false;

            host.panic_document_length = true;
            let mut length = 0_u64;
            // SAFETY: api.host is live and length is writable for this call.
            assert_eq!(
                unsafe { document_length(api.host, 1, 2, &mut length) },
                ManjaStatus::INTERNAL
            );
            host.panic_document_length = false;

            host.panic_document_read = true;
            let mut buffer = [0_u8; 3];
            let mut written = 0_usize;
            // SAFETY: api.host is live and buffer is writable for this call.
            assert_eq!(
                unsafe {
                    document_read(
                        api.host,
                        1,
                        2,
                        0,
                        buffer.as_mut_ptr(),
                        buffer.len(),
                        &mut written,
                    )
                },
                ManjaStatus::INTERNAL
            );
            host.panic_document_read = false;
        }

        # [test]
        fn syntax_service_glue_dispatches_all_callbacks_and_contains_panics() {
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

            // SAFETY: syntax lives for the duration of the test and is not moved.
            let built =
                unsafe { SyntaxServiceGlue::<TestSyntax>::build(pointer.cast::<std::ffi::c_void>()) };
            assert_eq!(built.instance, service.instance);
            assert!(built.create_session.is_some());

            let host = ManjaHostApiV1 {
                struct_size: size_of::<ManjaHostApiV1>() as u32,
                abi_major: PluginAbi::MAJOR,
                abi_minor: PluginAbi::MINOR,
                host: std::ptr::null_mut(),
                log: None,
                register_syntax_service: None,
                document_length: None,
                document_read: None,
                register_document_service: None,
                register_language_service: None,
            };
            let primary = TestSyntax::descriptor("rust");
            let injection = TestSyntax::descriptor("markdown");
            let catalog_languages = [
                std::ptr::from_ref(&primary),
                std::ptr::from_ref(&injection),
            ];
            let catalog = ManjaLanguageCatalogV1 {
                primary: std::ptr::from_ref(&primary),
                languages: catalog_languages.as_ptr(),
                language_count: catalog_languages.len(),
            };
            let create_session = service.create_session.expect("create_session callback");
            let mut session = 0_u64;
            // SAFETY: service.instance points to the live TestSyntax above.
            assert_eq!(
                unsafe {
                    create_session(
                        service.instance,
                        &host,
                        &catalog,
                        7,
                        2,
                        &mut session,
                    )
                },
                ManjaStatus::OK
            );
            assert_eq!(session, 99);

            let delta = ManjaEditDeltaV1 {
                version: 3,
                start_byte: 1,
                old_end_byte: 1,
                new_end_byte: 2,
            };
            let apply_edit = service.apply_edit.expect("apply_edit callback");
            // SAFETY: service.instance is live and delta is borrowed for this call.
            assert_eq!(
                unsafe { apply_edit(service.instance, session, 7, &delta) },
                ManjaStatus::OK
            );

            let sink = ManjaHighlightSinkV1 {
                struct_size: size_of::<ManjaHighlightSinkV1>() as u32,
                user_data: std::ptr::null_mut(),
                emit: None,
            };
            let highlight = service.highlight.expect("highlight callback");
            // SAFETY: service.instance is live and sink is borrowed for this call.
            assert_eq!(
                unsafe {
                    highlight(
                        service.instance,
                        session,
                        7,
                        2,
                        ManjaByteRange::new(0, 4),
                        &sink,
                    )
                },
                ManjaStatus::OK
            );

            let destroy_session = service.destroy_session.expect("destroy_session callback");
            // SAFETY: service.instance is live and session belongs to the handler.
            unsafe { destroy_session(service.instance, session) };
            assert_eq!(syntax.create_calls.load(Ordering::SeqCst), 1);
            assert_eq!(syntax.apply_calls.load(Ordering::SeqCst), 1);
            assert_eq!(syntax.highlight_calls.load(Ordering::SeqCst), 1);
            assert_eq!(syntax.destroy_calls.load(Ordering::SeqCst), 1);

            let mut null_session = 0_u64;
            // SAFETY: null context is explicitly rejected by i32 trampolines.
            assert_eq!(
                unsafe {
                    create_session(
                        std::ptr::null_mut(),
                        &host,
                        &catalog,
                        7,
                        2,
                        &mut null_session,
                    )
                },
                ManjaStatus::INVALID_ARGUMENT
            );
            // SAFETY: null context is explicitly rejected by i32 trampolines.
            assert_eq!(
                unsafe { apply_edit(std::ptr::null_mut(), session, 7, &delta) },
                ManjaStatus::INVALID_ARGUMENT
            );
            // SAFETY: null context is explicitly rejected by i32 trampolines.
            assert_eq!(
                unsafe {
                    highlight(
                        std::ptr::null_mut(),
                        session,
                        7,
                        2,
                        ManjaByteRange::new(0, 4),
                        &sink,
                    )
                },
                ManjaStatus::INVALID_ARGUMENT
            );
            // SAFETY: null context is guarded and ignored for void callbacks.
            unsafe { destroy_session(std::ptr::null_mut(), session) };
            assert_eq!(syntax.create_calls.load(Ordering::SeqCst), 1);
            assert_eq!(syntax.apply_calls.load(Ordering::SeqCst), 1);
            assert_eq!(syntax.highlight_calls.load(Ordering::SeqCst), 1);
            assert_eq!(syntax.destroy_calls.load(Ordering::SeqCst), 1);

            syntax.panic_create = true;
            let mut session = 0_u64;
            // SAFETY: service.instance points to the live TestSyntax above.
            assert_eq!(
                unsafe {
                    create_session(
                        service.instance,
                        &host,
                        &catalog,
                        7,
                        2,
                        &mut session,
                    )
                },
                ManjaStatus::INTERNAL
            );
            syntax.panic_create = false;

            syntax.panic_apply = true;
            // SAFETY: service.instance is live and delta is borrowed for this call.
            assert_eq!(
                unsafe { apply_edit(service.instance, 99, 7, &delta) },
                ManjaStatus::INTERNAL
            );
            syntax.panic_apply = false;

            syntax.panic_highlight = true;
            // SAFETY: service.instance is live and sink is borrowed for this call.
            assert_eq!(
                unsafe {
                    highlight(
                        service.instance,
                        99,
                        7,
                        2,
                        ManjaByteRange::new(0, 4),
                        &sink,
                    )
                },
                ManjaStatus::INTERNAL
            );
            syntax.panic_highlight = false;

            syntax.panic_destroy = true;
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                // SAFETY: service.instance points to the live TestSyntax above.
                unsafe { destroy_session(service.instance, 99) };
            }));
            assert!(result.is_ok());
            syntax.panic_destroy = false;
            assert_eq!(syntax.create_calls.load(Ordering::SeqCst), 2);
            assert_eq!(syntax.apply_calls.load(Ordering::SeqCst), 2);
            assert_eq!(syntax.highlight_calls.load(Ordering::SeqCst), 2);
            assert_eq!(syntax.destroy_calls.load(Ordering::SeqCst), 2);
        }

        # [test]
        fn document_service_glue_dispatches_all_callbacks_and_contains_panics() {
            let mut document = TestDocument::new();
            let pointer = document.handler_pointer();
            // SAFETY: document lives for the duration of the test and is not moved.
            let service =
                unsafe { DocumentServiceGlue::<TestDocument>::with_handler(pointer) };
            assert_eq!(
                service.struct_size as usize,
                size_of::<ManjaDocumentServiceV1>()
            );
            assert_eq!(service.abi_major, PluginAbi::MAJOR);
            assert_eq!(service.abi_minor, PluginAbi::MINOR);
            assert_eq!(service.instance, pointer.cast::<std::ffi::c_void>());
            assert!(service.length.is_some());
            assert!(service.read.is_some());

            // SAFETY: document lives for the duration of the test and is not moved.
            let built = unsafe {
                DocumentServiceGlue::<TestDocument>::build(pointer.cast::<std::ffi::c_void>())
            };
            assert_eq!(built.instance, service.instance);
            assert!(built.length.is_some());

            let length = service.length.expect("length callback");
            let mut total = 0_u64;
            // SAFETY: service.instance points to the live TestDocument above.
            assert_eq!(
                unsafe { length(service.instance, 1, 2, &mut total) },
                ManjaStatus::OK
            );
            assert_eq!(total, 5);

            let read = service.read.expect("read callback");
            let mut buffer = [0_u8; 3];
            let mut written = 0_usize;
            // SAFETY: service.instance is live and buffer is writable for this call.
            assert_eq!(
                unsafe {
                    read(
                        service.instance,
                        1,
                        2,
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
            assert_eq!(document.length_calls.load(Ordering::SeqCst), 1);
            assert_eq!(document.read_calls.load(Ordering::SeqCst), 1);

            let mut null_total = 0_u64;
            // SAFETY: null context is explicitly rejected by i32 trampolines.
            assert_eq!(
                unsafe { length(std::ptr::null_mut(), 1, 2, &mut null_total) },
                ManjaStatus::INVALID_ARGUMENT
            );
            let mut null_buffer = [0_u8; 3];
            let mut null_written = 0_usize;
            assert_eq!(
                unsafe {
                    read(
                        std::ptr::null_mut(),
                        1,
                        2,
                        0,
                        null_buffer.as_mut_ptr(),
                        null_buffer.len(),
                        &mut null_written,
                    )
                },
                ManjaStatus::INVALID_ARGUMENT
            );
            assert_eq!(document.length_calls.load(Ordering::SeqCst), 1);
            assert_eq!(document.read_calls.load(Ordering::SeqCst), 1);

            document.panic_length = true;
            let mut total = 0_u64;
            // SAFETY: service.instance points to the live TestDocument above.
            assert_eq!(
                unsafe { length(service.instance, 1, 2, &mut total) },
                ManjaStatus::INTERNAL
            );
            document.panic_length = false;

            document.panic_read = true;
            let mut buffer = [0_u8; 3];
            let mut written = 0_usize;
            // SAFETY: service.instance is live and buffer is writable for this call.
            assert_eq!(
                unsafe {
                    read(
                        service.instance,
                        1,
                        2,
                        0,
                        buffer.as_mut_ptr(),
                        buffer.len(),
                        &mut written,
                    )
                },
                ManjaStatus::INTERNAL
            );
            document.panic_read = false;
            assert_eq!(document.length_calls.load(Ordering::SeqCst), 2);
            assert_eq!(document.read_calls.load(Ordering::SeqCst), 2);
        }

        # [test]
        fn language_service_glue_dispatches_descriptor_and_contains_panics() {
            let mut language = TestLanguage::new();
            let pointer = language.handler_pointer();
            let expected = language.descriptor_pointer();
            // SAFETY: language lives for the duration of the test and is not moved.
            let service = unsafe { LanguageServiceGlue::<TestLanguage>::with_handler(pointer) };
            assert_eq!(
                service.struct_size as usize,
                size_of::<ManjaLanguageServiceV1>()
            );
            assert_eq!(service.abi_major, PluginAbi::MAJOR);
            assert_eq!(service.abi_minor, PluginAbi::MINOR);
            assert_eq!(service.instance, pointer.cast::<std::ffi::c_void>());
            assert!(service.descriptor.is_some());

            // SAFETY: language lives for the duration of the test and is not moved.
            let built = unsafe {
                LanguageServiceGlue::<TestLanguage>::build(pointer.cast::<std::ffi::c_void>())
            };
            assert_eq!(built.instance, service.instance);
            assert!(built.descriptor.is_some());

            let descriptor = service.descriptor.expect("descriptor callback");
            let mut found: *const ManjaLanguageDescriptorV1 = std::ptr::null();
            // SAFETY: service.instance points to the live TestLanguage above.
            assert_eq!(
                unsafe { descriptor(service.instance, &mut found) },
                ManjaStatus::OK
            );
            assert_eq!(found, expected);
            assert_eq!(language.descriptor_calls.load(Ordering::SeqCst), 1);

            let mut null_found: *const ManjaLanguageDescriptorV1 = std::ptr::null();
            // SAFETY: null context is explicitly rejected by i32 trampolines.
            assert_eq!(
                unsafe { descriptor(std::ptr::null_mut(), &mut null_found) },
                ManjaStatus::INVALID_ARGUMENT
            );
            assert_eq!(language.descriptor_calls.load(Ordering::SeqCst), 1);

            language.panic_descriptor = true;
            let mut panic_found: *const ManjaLanguageDescriptorV1 = std::ptr::null();
            // SAFETY: service.instance points to the live TestLanguage above.
            assert_eq!(
                unsafe { descriptor(service.instance, &mut panic_found) },
                ManjaStatus::INTERNAL
            );
            language.panic_descriptor = false;
            assert_eq!(language.descriptor_calls.load(Ordering::SeqCst), 2);
        }

        # [test]
        fn language_catalog_round_trips_through_syntax_create_session() {
            let mut syntax = TestSyntax::new();
            let pointer = syntax.handler_pointer();
            let raw = unsafe { SyntaxServiceGlue::<TestSyntax>::with_handler(pointer) };
            let service = SyntaxService {
                instance: raw.instance,
                create_session: raw.create_session,
                apply_edit: raw.apply_edit,
                highlight: raw.highlight,
                destroy_session: raw.destroy_session,
            };
            let mut host = TestHost::new();
            let host_api =
                unsafe { HostGlue::<TestHost>::with_handler(host.handler_pointer()) };
            let primary = TestSyntax::descriptor("rust");
            let injection = TestSyntax::descriptor("markdown");
            let catalog_languages = [
                std::ptr::from_ref(&primary),
                std::ptr::from_ref(&injection),
            ];
            let catalog = ManjaLanguageCatalogV1 {
                primary: std::ptr::from_ref(&primary),
                languages: catalog_languages.as_ptr(),
                language_count: catalog_languages.len(),
            };
            let copied = catalog;
            assert_eq!(copied, catalog);
            assert_eq!(
                unsafe {
                    service.compute(
                        &host_api,
                        SyntaxCall::CreateSession {
                            catalog,
                            document: 7,
                            version: 2,
                        },
                    )
                },
                Ok(SyntaxReply::Session(99))
            );
            assert_eq!(unsafe { (&*catalog.primary).id.to_str() }, Some("rust"));
            assert_eq!(catalog.language_count, 2);
            assert_eq!(
                unsafe { *catalog.languages },
                std::ptr::from_ref(&primary)
            );
            assert_eq!(
                unsafe { *catalog.languages.add(1) },
                std::ptr::from_ref(&injection)
            );
            assert_eq!(syntax.create_calls.load(Ordering::SeqCst), 1);
        }

        abi::export_plugin_descriptor!(DescriptorSource::descriptor);

        # [test]
        fn export_plugin_descriptor_macro_forwards_symbol() {
            assert_eq!(
                PluginAbi::ENTRY_SYMBOL,
                b"manja_plugin_descriptor_v1\0"
            );
            // SAFETY: the generated export returns a pointer to a static descriptor.
            let pointer = unsafe { manja_plugin_descriptor_v1() };
            assert_eq!(pointer, &EXPORT_DESCRIPTOR.0 as *const _);
            // SAFETY: pointer targets the static descriptor above.
            let descriptor = unsafe { &*pointer };
            assert_eq!(
                descriptor.struct_size as usize,
                size_of::<ManjaPluginDescriptorV1>()
            );
        }
        }
    }

    fn service_tests_tokens(&self) -> TokenStream {
        quote! {
            #[allow(unused_imports)]
            use super::*;
            use std::any::TypeId;
            use std::ffi::c_void;
            use std::sync::Arc;
            use std::sync::atomic::{AtomicBool, AtomicUsize};

            struct TestServiceEntry {
                plugin_id: String,
                active: AtomicBool,
                host_api: usize,
                calls: AtomicUsize,
                last_host: AtomicUsize,
                drops: Arc<AtomicUsize>,
            }

            impl TestServiceEntry {
                fn new(
                    plugin_id: &str,
                    active: bool,
                    host_api: *const ManjaHostApiV1,
                    drops: Arc<AtomicUsize>,
                ) -> Self {
                    Self {
                        plugin_id: plugin_id.to_owned(),
                        active: AtomicBool::new(active),
                        host_api: host_api as usize,
                        calls: AtomicUsize::new(0),
                        last_host: AtomicUsize::new(0),
                        drops,
                    }
                }
            }

            impl Drop for TestServiceEntry {
                fn drop(&mut self) {
                    self.drops.fetch_add(1, Ordering::SeqCst);
                }
            }

            impl ServiceEntrySource for TestServiceEntry {
                fn plugin_id(&self) -> &str {
                    &self.plugin_id
                }

                fn is_active(&self) -> bool {
                    self.active.load(Ordering::SeqCst)
                }

                fn host_api(&self) -> *const ManjaHostApiV1 {
                    self.host_api as *const ManjaHostApiV1
                }

                fn vtable_ptr(&self, type_id: TypeId) -> Option<*const ()> {
                    if type_id == TypeId::of::<Self>() {
                        Some(std::ptr::from_ref(self).cast::<()>())
                    } else {
                        None
                    }
                }
            }

            impl ServiceVtable for TestServiceEntry {
                const MULTIPLE: bool = false;
                type Call = u32;
                type Reply = u32;

                unsafe fn compute(
                    &self,
                    host: *const ManjaHostApiV1,
                    call: Self::Call,
                ) -> Result<Self::Reply, i32> {
                    self.calls.fetch_add(1, Ordering::SeqCst);
                    self.last_host.store(host as usize, Ordering::SeqCst);
                    if call == 0 {
                        Err(ManjaStatus::NOT_FOUND)
                    } else {
                        Ok(call + 1)
                    }
                }
            }

            #[derive(Debug, Eq, PartialEq)]
            enum TestServiceError {
                Inactive,
                TypeMismatch,
                Status { plugin_id: String, status: i32 },
            }

            impl ServiceErrorFactory for TestServiceError {
                fn service_inactive() -> Self {
                    Self::Inactive
                }

                fn service_type_mismatch() -> Self {
                    Self::TypeMismatch
                }

                fn service_status(plugin_id: &str, status: i32) -> Self {
                    Self::Status {
                        plugin_id: plugin_id.to_owned(),
                        status,
                    }
                }
            }

            # [test]
            fn plugin_service_clone_destroy_and_entry_lifetime() {
                let mut host = TestHost::new();
                let host_api =
                    unsafe { HostGlue::<TestHost>::with_handler(host.handler_pointer()) };
                let host_ptr = std::ptr::from_ref(&host_api);
                let drops = Arc::new(AtomicUsize::new(0));
                let entry = Arc::new(TestServiceEntry::new(
                    "demo.plugin",
                    true,
                    host_ptr,
                    Arc::clone(&drops),
                ));
                assert_eq!(Arc::strong_count(&entry), 1);
                let source: Arc<dyn ServiceEntrySource> = entry.clone();
                let handle = PluginService::<TestServiceEntry, TestServiceError>::new(source);
                assert_eq!(Arc::strong_count(&entry), 2);
                assert_eq!(handle.plugin_id(), "demo.plugin");
                assert!(handle.is_available());
                let cloned = handle.clone();
                assert_eq!(Arc::strong_count(&entry), 3);
                assert_eq!(cloned.plugin_id(), "demo.plugin");
                assert!(cloned.is_available());
                entry.active.store(false, Ordering::SeqCst);
                assert!(!handle.is_available());
                assert!(!cloned.is_available());
                cloned.destroy();
                assert_eq!(Arc::strong_count(&entry), 2);
                drop(entry);
                assert_eq!(drops.load(Ordering::SeqCst), 0);
                assert_eq!(handle.plugin_id(), "demo.plugin");
                assert!(!handle.is_available());
                handle.destroy();
                assert_eq!(drops.load(Ordering::SeqCst), 1);
            }

            # [test]
            fn plugin_service_dispatches_and_maps_errors() {
                let mut host = TestHost::new();
                let host_api =
                    unsafe { HostGlue::<TestHost>::with_handler(host.handler_pointer()) };
                let host_ptr = std::ptr::from_ref(&host_api);
                let drops = Arc::new(AtomicUsize::new(0));
                let entry = Arc::new(TestServiceEntry::new(
                    "status.plugin",
                    true,
                    host_ptr,
                    Arc::clone(&drops),
                ));
                let source: Arc<dyn ServiceEntrySource> = entry.clone();
                let handle = PluginService::<TestServiceEntry, TestServiceError>::new(source);
                assert_eq!(handle.compute(5), Ok(6));
                assert_eq!(entry.calls.load(Ordering::SeqCst), 1);
                assert_eq!(
                    entry.last_host.load(Ordering::SeqCst),
                    host_ptr as usize
                );
                assert_eq!(
                    handle.compute(0),
                    Err(TestServiceError::Status {
                        plugin_id: "status.plugin".to_owned(),
                        status: ManjaStatus::NOT_FOUND,
                    })
                );
                assert_eq!(entry.calls.load(Ordering::SeqCst), 2);
                entry.active.store(false, Ordering::SeqCst);
                assert_eq!(handle.compute(5), Err(TestServiceError::Inactive));
                assert_eq!(entry.calls.load(Ordering::SeqCst), 2);
                entry.active.store(true, Ordering::SeqCst);
                let source: Arc<dyn ServiceEntrySource> = entry.clone();
                let mismatch = PluginService::<SyntaxService, TestServiceError>::new(source);
                assert!(matches!(
                    mismatch.compute(SyntaxCall::DestroySession { session: 99 }),
                    Err(TestServiceError::TypeMismatch)
                ));
                assert_eq!(entry.calls.load(Ordering::SeqCst), 2);
                handle.destroy();
                mismatch.destroy();
                assert_eq!(drops.load(Ordering::SeqCst), 0);
                drop(entry);
                assert_eq!(drops.load(Ordering::SeqCst), 1);
            }

            # [test]
            fn manja_session_alias_preserves_u64_handle_layout() {
                let session: ManjaSession = 7_u64;
                assert_eq!(session, 7_u64);
                assert_eq!(size_of::<ManjaSession>(), size_of::<u64>());
                let raw: u64 = session;
                assert_eq!(raw, 7_u64);
                assert!(PluginAbi::HEADER.contains("typedef uint64_t ManjaSession;"));
            }

            # [test]
            fn service_vtable_multiple_flags_match_schema() {
                const { assert!(<LanguageService as ServiceVtable>::MULTIPLE); };
                const { assert!(!<SyntaxService as ServiceVtable>::MULTIPLE); };
                const { assert!(!<DocumentService as ServiceVtable>::MULTIPLE); };
            }

            # [test]
            fn language_service_compute_dispatches_descriptor_reply() {
                let mut language = TestLanguage::new();
                let pointer = language.handler_pointer();
                let expected = language.descriptor_pointer();
                let raw = unsafe { LanguageServiceGlue::<TestLanguage>::with_handler(pointer) };
                let service = LanguageService {
                    instance: raw.instance,
                    descriptor: raw.descriptor,
                };
                let mut host = TestHost::new();
                let host_api =
                    unsafe { HostGlue::<TestHost>::with_handler(host.handler_pointer()) };

                assert_eq!(
                    unsafe { service.compute(&host_api, LanguageCall::Descriptor {}) },
                    Ok(LanguageReply::Descriptor(expected))
                );
                assert_eq!(language.descriptor_calls.load(Ordering::SeqCst), 1);

                let missing = LanguageService {
                    descriptor: None,
                    ..service
                };
                assert_eq!(
                    unsafe { missing.compute(&host_api, LanguageCall::Descriptor {}) },
                    Err(ManjaStatus::INVALID_ARGUMENT)
                );
                assert_eq!(language.descriptor_calls.load(Ordering::SeqCst), 1);

                let null_context = LanguageService {
                    instance: std::ptr::null_mut(),
                    ..service
                };
                assert_eq!(
                    unsafe { null_context.compute(&host_api, LanguageCall::Descriptor {}) },
                    Err(ManjaStatus::INVALID_ARGUMENT)
                );
                assert_eq!(language.descriptor_calls.load(Ordering::SeqCst), 1);

                language.panic_descriptor = true;
                assert_eq!(
                    unsafe { service.compute(&host_api, LanguageCall::Descriptor {}) },
                    Err(ManjaStatus::INTERNAL)
                );
                language.panic_descriptor = false;
                assert!(!language.panic_descriptor);
                assert_eq!(language.descriptor_calls.load(Ordering::SeqCst), 2);
            }

            # [test]
            fn syntax_service_compute_dispatches_every_call_and_reply() {
                let mut syntax = TestSyntax::new();
                let pointer = syntax.handler_pointer();
                let raw = unsafe { SyntaxServiceGlue::<TestSyntax>::with_handler(pointer) };
                let service = SyntaxService {
                    instance: raw.instance,
                    create_session: raw.create_session,
                    apply_edit: raw.apply_edit,
                    highlight: raw.highlight,
                    destroy_session: raw.destroy_session,
                };
                let mut host = TestHost::new();
                let host_api =
                    unsafe { HostGlue::<TestHost>::with_handler(host.handler_pointer()) };
                let primary = TestSyntax::descriptor("rust");
                let injection = TestSyntax::descriptor("markdown");
                let catalog_languages = [
                    std::ptr::from_ref(&primary),
                    std::ptr::from_ref(&injection),
                ];
                let catalog = ManjaLanguageCatalogV1 {
                    primary: std::ptr::from_ref(&primary),
                    languages: catalog_languages.as_ptr(),
                    language_count: catalog_languages.len(),
                };

                assert_eq!(
                    unsafe {
                        service.compute(
                            &host_api,
                            SyntaxCall::CreateSession {
                                catalog,
                                document: 7,
                                version: 2,
                            },
                        )
                    },
                    Ok(SyntaxReply::Session(99))
                );
                let delta = ManjaEditDeltaV1 {
                    version: 3,
                    start_byte: 1,
                    old_end_byte: 1,
                    new_end_byte: 2,
                };
                assert_eq!(
                    unsafe {
                        service.compute(
                            &host_api,
                            SyntaxCall::ApplyEdit {
                                session: 99,
                                document: 7,
                                delta,
                            },
                        )
                    },
                    Ok(SyntaxReply::Done)
                );
                let sink = ManjaHighlightSinkV1 {
                    struct_size: size_of::<ManjaHighlightSinkV1>() as u32,
                    user_data: std::ptr::null_mut(),
                    emit: None,
                };
                assert_eq!(
                    unsafe {
                        service.compute(
                            &host_api,
                            SyntaxCall::Highlight {
                                session: 99,
                                document: 7,
                                version: 2,
                                range: ManjaByteRange::new(0, 4),
                                sink,
                            },
                        )
                    },
                    Ok(SyntaxReply::Done)
                );
                assert_eq!(
                    unsafe {
                        service.compute(
                            &host_api,
                            SyntaxCall::DestroySession { session: 99 },
                        )
                    },
                    Ok(SyntaxReply::Done)
                );
                assert_eq!(syntax.create_calls.load(Ordering::SeqCst), 1);
                assert_eq!(syntax.apply_calls.load(Ordering::SeqCst), 1);
                assert_eq!(syntax.highlight_calls.load(Ordering::SeqCst), 1);
                assert_eq!(syntax.destroy_calls.load(Ordering::SeqCst), 1);
            }

            # [test]
            fn syntax_service_compute_handles_missing_callbacks_errors_and_host() {
                let mut syntax = TestSyntax::new();
                let pointer = syntax.handler_pointer();
                let raw = unsafe { SyntaxServiceGlue::<TestSyntax>::with_handler(pointer) };
                let service = SyntaxService {
                    instance: raw.instance,
                    create_session: raw.create_session,
                    apply_edit: raw.apply_edit,
                    highlight: raw.highlight,
                    destroy_session: raw.destroy_session,
                };
                let mut host = TestHost::new();
                let host_api =
                    unsafe { HostGlue::<TestHost>::with_handler(host.handler_pointer()) };
                let primary = TestSyntax::descriptor("rust");
                let injection = TestSyntax::descriptor("markdown");
                let catalog_languages = [
                    std::ptr::from_ref(&primary),
                    std::ptr::from_ref(&injection),
                ];
                let catalog = ManjaLanguageCatalogV1 {
                    primary: std::ptr::from_ref(&primary),
                    languages: catalog_languages.as_ptr(),
                    language_count: catalog_languages.len(),
                };

                let missing_create = SyntaxService {
                    create_session: None,
                    ..service
                };
                assert_eq!(
                    unsafe {
                        missing_create.compute(
                            &host_api,
                            SyntaxCall::CreateSession {
                                catalog,
                                document: 7,
                                version: 2,
                            },
                        )
                    },
                    Err(ManjaStatus::INVALID_ARGUMENT)
                );
                let missing_apply = SyntaxService {
                    apply_edit: None,
                    ..service
                };
                assert_eq!(
                    unsafe {
                        missing_apply.compute(
                            &host_api,
                            SyntaxCall::ApplyEdit {
                                session: 99,
                                document: 7,
                                delta: ManjaEditDeltaV1 {
                                    version: 3,
                                    start_byte: 1,
                                    old_end_byte: 1,
                                    new_end_byte: 2,
                                },
                            },
                        )
                    },
                    Err(ManjaStatus::INVALID_ARGUMENT)
                );
                let missing_highlight = SyntaxService {
                    highlight: None,
                    ..service
                };
                assert_eq!(
                    unsafe {
                        missing_highlight.compute(
                            &host_api,
                            SyntaxCall::Highlight {
                                session: 99,
                                document: 7,
                                version: 2,
                                range: ManjaByteRange::new(0, 4),
                                sink: ManjaHighlightSinkV1 {
                                    struct_size: size_of::<ManjaHighlightSinkV1>() as u32,
                                    user_data: std::ptr::null_mut(),
                                    emit: None,
                                },
                            },
                        )
                    },
                    Err(ManjaStatus::INVALID_ARGUMENT)
                );
                let missing_destroy = SyntaxService {
                    destroy_session: None,
                    ..service
                };
                assert_eq!(
                    unsafe {
                        missing_destroy.compute(
                            &host_api,
                            SyntaxCall::DestroySession { session: 99 },
                        )
                    },
                    Ok(SyntaxReply::Done)
                );

                let missing_primary = TestSyntax::descriptor("missing");
                let missing_injection = TestSyntax::descriptor("markdown");
                let missing_languages = [
                    std::ptr::from_ref(&missing_primary),
                    std::ptr::from_ref(&missing_injection),
                ];
                let missing_catalog = ManjaLanguageCatalogV1 {
                    primary: std::ptr::from_ref(&missing_primary),
                    languages: missing_languages.as_ptr(),
                    language_count: missing_languages.len(),
                };
                assert_eq!(
                    unsafe {
                        service.compute(
                            &host_api,
                            SyntaxCall::CreateSession {
                                catalog: missing_catalog,
                                document: 7,
                                version: 2,
                            },
                        )
                    },
                    Err(ManjaStatus::NOT_FOUND)
                );
                assert_eq!(
                    unsafe {
                        service.compute(
                            std::ptr::null(),
                            SyntaxCall::CreateSession {
                                catalog,
                                document: 7,
                                version: 2,
                            },
                        )
                    },
                    Err(ManjaStatus::INVALID_ARGUMENT)
                );
                assert_eq!(
                    unsafe {
                        service.compute(
                            &host_api,
                            SyntaxCall::ApplyEdit {
                                session: 99,
                                document: 7,
                                delta: ManjaEditDeltaV1 {
                                    version: 99,
                                    start_byte: 0,
                                    old_end_byte: 0,
                                    new_end_byte: 0,
                                },
                            },
                        )
                    },
                    Err(ManjaStatus::INVALID_ARGUMENT)
                );
                syntax.panic_apply = true;
                assert!(syntax.panic_apply);
                assert_eq!(
                    unsafe {
                        service.compute(
                            &host_api,
                            SyntaxCall::ApplyEdit {
                                session: 99,
                                document: 7,
                                delta: ManjaEditDeltaV1 {
                                    version: 3,
                                    start_byte: 1,
                                    old_end_byte: 1,
                                    new_end_byte: 2,
                                },
                            },
                        )
                    },
                    Err(ManjaStatus::INTERNAL)
                );
                syntax.panic_apply = false;
                assert!(!syntax.panic_apply);
            }

            # [test]
            fn document_service_compute_dispatches_every_call_and_limits() {
                let mut document = TestDocument::new();
                let pointer = document.handler_pointer();
                let raw =
                    unsafe { DocumentServiceGlue::<TestDocument>::with_handler(pointer) };
                let service = DocumentService {
                    instance: raw.instance,
                    length: raw.length,
                    read: raw.read,
                };
                let mut host = TestHost::new();
                let host_api =
                    unsafe { HostGlue::<TestHost>::with_handler(host.handler_pointer()) };

                assert_eq!(
                    unsafe {
                        service.compute(
                            &host_api,
                            DocumentCall::Length {
                                document: 1,
                                version: 2,
                            },
                        )
                    },
                    Ok(DocumentReply::Length(5))
                );
                assert_eq!(
                    unsafe {
                        service.compute(
                            &host_api,
                            DocumentCall::Read {
                                document: 1,
                                version: 2,
                                offset: 1,
                                capacity: 3,
                            },
                        )
                    },
                    Ok(DocumentReply::Read(b"ell".to_vec()))
                );
                assert_eq!(
                    unsafe {
                        service.compute(
                            &host_api,
                            DocumentCall::Read {
                                document: 1,
                                version: 2,
                                offset: 0,
                                capacity: 0,
                            },
                        )
                    },
                    Ok(DocumentReply::Read(Vec::new()))
                );
                let reads = document.read_calls.load(Ordering::SeqCst);
                assert_eq!(
                    unsafe {
                        service.compute(
                            &host_api,
                            DocumentCall::Read {
                                document: 1,
                                version: 2,
                                offset: 0,
                                capacity: MAX_STRING_BYTES + 1,
                            },
                        )
                    },
                    Err(ManjaStatus::LIMIT)
                );
                assert_eq!(document.read_calls.load(Ordering::SeqCst), reads);

                unsafe extern "C" fn overreport_read(
                    _instance: *mut c_void,
                    _document: u64,
                    _version: u64,
                    _offset: u64,
                    buffer: *mut u8,
                    capacity: usize,
                    out_written: *mut usize,
                ) -> i32 {
                    if capacity > 0 && !buffer.is_null() {
                        // SAFETY: buffer is writable for capacity bytes per the ABI.
                        unsafe { std::ptr::write_bytes(buffer, b'x', capacity) };
                    }
                    if !out_written.is_null() {
                        // SAFETY: out_written is writable per the ABI.
                        unsafe { out_written.write(capacity.saturating_add(5)) };
                    }
                    ManjaStatus::OK
                }
                let overreport = DocumentService {
                    read: Some(overreport_read),
                    ..service
                };
                assert_eq!(
                    unsafe {
                        overreport.compute(
                            &host_api,
                            DocumentCall::Read {
                                document: 1,
                                version: 2,
                                offset: 0,
                                capacity: 3,
                            },
                        )
                    },
                    Ok(DocumentReply::Read(vec![b'x'; 3]))
                );

                let missing_length = DocumentService {
                    length: None,
                    ..service
                };
                assert_eq!(
                    unsafe {
                        missing_length.compute(
                            &host_api,
                            DocumentCall::Length {
                                document: 1,
                                version: 2,
                            },
                        )
                    },
                    Err(ManjaStatus::INVALID_ARGUMENT)
                );
                let missing_read = DocumentService { read: None, ..service };
                assert_eq!(
                    unsafe {
                        missing_read.compute(
                            &host_api,
                            DocumentCall::Read {
                                document: 1,
                                version: 2,
                                offset: 0,
                                capacity: 3,
                            },
                        )
                    },
                    Err(ManjaStatus::INVALID_ARGUMENT)
                );
                assert_eq!(
                    unsafe {
                        service.compute(
                            &host_api,
                            DocumentCall::Length {
                                document: 99,
                                version: 2,
                            },
                        )
                    },
                    Err(ManjaStatus::INVALID_ARGUMENT)
                );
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
            pub(super) document: Vec<u8>,
            pub(super) registered_services: AtomicUsize,
            pub(super) registered_document_services: AtomicUsize,
            pub(super) registered_language_services: AtomicUsize,
            pub(super) panic_log: bool,
            pub(super) panic_register_syntax_service: bool,
            pub(super) panic_register_document_service: bool,
            pub(super) panic_register_language_service: bool,
            pub(super) panic_document_length: bool,
            pub(super) panic_document_read: bool,
        }

        impl TestHost {
            pub(super) fn new() -> Self {
                Self {
                    logs: Mutex::new(Vec::new()),
                    document: b"hello".to_vec(),
                    registered_services: AtomicUsize::new(0),
                    registered_document_services: AtomicUsize::new(0),
                    registered_language_services: AtomicUsize::new(0),
                    panic_log: false,
                    panic_register_syntax_service: false,
                    panic_register_document_service: false,
                    panic_register_language_service: false,
                    panic_document_length: false,
                    panic_document_read: false,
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

            fn register_syntax_service(&self, service: *const ManjaSyntaxServiceV1) -> i32 {
                if self.panic_register_syntax_service {
                    panic!("test register_syntax_service panic");
                }
                if service.is_null() {
                    return ManjaStatus::INVALID_ARGUMENT;
                }
                self.registered_services.fetch_add(1, Ordering::SeqCst);
                ManjaStatus::OK
            }

            fn register_document_service(
                &self,
                service: *const ManjaDocumentServiceV1,
            ) -> i32 {
                if self.panic_register_document_service {
                    panic!("test register_document_service panic");
                }
                if service.is_null() {
                    return ManjaStatus::INVALID_ARGUMENT;
                }
                self.registered_document_services.fetch_add(1, Ordering::SeqCst);
                ManjaStatus::OK
            }

            fn register_language_service(
                &self,
                service: *const ManjaLanguageServiceV1,
            ) -> i32 {
                if self.panic_register_language_service {
                    panic!("test register_language_service panic");
                }
                if service.is_null() {
                    return ManjaStatus::INVALID_ARGUMENT;
                }
                self.registered_language_services.fetch_add(1, Ordering::SeqCst);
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
                if self.panic_document_read {
                    panic!("test document read panic");
                }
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
            pub(super) panic_apply: bool,
            pub(super) panic_highlight: bool,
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
                    panic_apply: false,
                    panic_highlight: false,
                    panic_destroy: false,
                }
            }

            pub(super) fn handler_pointer(&mut self) -> *mut Self {
                self as *mut Self
            }

            pub(super) fn descriptor(id: &'static str) -> ManjaLanguageDescriptorV1 {
                let mut language = ManjaLanguageDescriptorV1::empty();
                language.id = ManjaString::from_text(id);
                language.display_name = ManjaString::from_text("Test Language");
                language
            }
        }

        impl SyntaxServiceHandler for TestSyntax {
            fn create_session(
                &self,
                host: *const ManjaHostApiV1,
                catalog: *const ManjaLanguageCatalogV1,
                document: u64,
                version: u64,
                out_session: *mut ManjaSession,
            ) -> i32 {
                self.create_calls.fetch_add(1, Ordering::SeqCst);
                if self.panic_create {
                    panic!("test create_session panic");
                }
                if host.is_null() || catalog.is_null() || out_session.is_null() {
                    return ManjaStatus::INVALID_ARGUMENT;
                }
                // SAFETY: catalog is non-null and borrowed for the duration of the call.
                let catalog = unsafe { &*catalog };
                if catalog.primary.is_null()
                    || catalog.languages.is_null()
                    || catalog.language_count != 2
                {
                    return ManjaStatus::INVALID_ARGUMENT;
                }
                // SAFETY: primary is non-null and borrowed for the duration of the call.
                let primary = unsafe { &*catalog.primary };
                if primary.id.as_bytes() != b"rust".as_slice() {
                    return ManjaStatus::NOT_FOUND;
                }
                // SAFETY: languages points to language_count readable pointers.
                let languages =
                    unsafe { std::slice::from_raw_parts(catalog.languages, catalog.language_count) };
                if languages[0] != catalog.primary || languages[1].is_null() {
                    return ManjaStatus::INVALID_ARGUMENT;
                }
                // SAFETY: languages[1] is non-null and borrowed for the duration of the call.
                let injection = unsafe { &*languages[1] };
                if injection.id.as_bytes() != b"markdown".as_slice() {
                    return ManjaStatus::INVALID_ARGUMENT;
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
                session: ManjaSession,
                document: u64,
                delta: *const ManjaEditDeltaV1,
            ) -> i32 {
                self.apply_calls.fetch_add(1, Ordering::SeqCst);
                if self.panic_apply {
                    panic!("test apply_edit panic");
                }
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
                session: ManjaSession,
                document: u64,
                version: u64,
                range: ManjaByteRange,
                sink: *const ManjaHighlightSinkV1,
            ) -> i32 {
                self.highlight_calls.fetch_add(1, Ordering::SeqCst);
                if self.panic_highlight {
                    panic!("test highlight panic");
                }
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

            fn destroy_session(&self, session: ManjaSession) {
                self.destroy_calls.fetch_add(1, Ordering::SeqCst);
                if self.panic_destroy {
                    panic!("test destroy_session panic");
                }
                assert_eq!(session, 99);
            }
        }
        }
    }

    fn test_document_tokens(&self) -> TokenStream {
        let struct_keyword = syn::token::Struct::default();
        quote! {
            #[allow(unused_imports)]
            use super::*;
            use std::sync::atomic::{AtomicUsize, Ordering};
        pub(super) #struct_keyword TestDocument {
            pub(super) length_calls: AtomicUsize,
            pub(super) read_calls: AtomicUsize,
            pub(super) panic_length: bool,
            pub(super) panic_read: bool,
        }

        impl TestDocument {
            pub(super) fn new() -> Self {
                Self {
                    length_calls: AtomicUsize::new(0),
                    read_calls: AtomicUsize::new(0),
                    panic_length: false,
                    panic_read: false,
                }
            }

            pub(super) fn handler_pointer(&mut self) -> *mut Self {
                self as *mut Self
            }
        }

        impl DocumentServiceHandler for TestDocument {
            fn length(&self, document: u64, version: u64, out_length: *mut u64) -> i32 {
                self.length_calls.fetch_add(1, Ordering::SeqCst);
                if self.panic_length {
                    panic!("test document length panic");
                }
                if out_length.is_null() || document != 1 || version != 2 {
                    return ManjaStatus::INVALID_ARGUMENT;
                }
                // SAFETY: out_length is non-null and writable for this callback.
                unsafe { out_length.write(5) };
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
                self.read_calls.fetch_add(1, Ordering::SeqCst);
                if self.panic_read {
                    panic!("test document read panic");
                }
                if out_written.is_null()
                    || (capacity > 0 && buffer.is_null())
                    || document != 1
                    || version != 2
                {
                    return ManjaStatus::INVALID_ARGUMENT;
                }
                let source = b"hello";
                let Ok(offset) = usize::try_from(offset) else {
                    return ManjaStatus::INVALID_ARGUMENT;
                };
                if offset > source.len() {
                    return ManjaStatus::INVALID_ARGUMENT;
                }
                let available = &source[offset..];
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

    fn test_language_tokens(&self) -> TokenStream {
        let struct_keyword = syn::token::Struct::default();
        quote! {
            #[allow(unused_imports)]
            use super::*;
            use std::sync::atomic::{AtomicUsize, Ordering};
        pub(super) #struct_keyword TestLanguage {
            pub(super) language: ManjaLanguageDescriptorV1,
            pub(super) descriptor_calls: AtomicUsize,
            pub(super) panic_descriptor: bool,
        }

        impl TestLanguage {
            pub(super) fn new() -> Self {
                let mut language = ManjaLanguageDescriptorV1::empty();
                language.id = ManjaString::from_text("test-language");
                language.display_name = ManjaString::from_text("Test Language");
                Self {
                    language,
                    descriptor_calls: AtomicUsize::new(0),
                    panic_descriptor: false,
                }
            }

            pub(super) fn handler_pointer(&mut self) -> *mut Self {
                self as *mut Self
            }

            pub(super) fn descriptor_pointer(&self) -> *const ManjaLanguageDescriptorV1 {
                std::ptr::from_ref(&self.language)
            }
        }

        impl LanguageServiceHandler for TestLanguage {
            fn descriptor(
                &self,
                out_language: *mut *const ManjaLanguageDescriptorV1,
            ) -> i32 {
                self.descriptor_calls.fetch_add(1, Ordering::SeqCst);
                if self.panic_descriptor {
                    panic!("test descriptor panic");
                }
                if out_language.is_null() {
                    return ManjaStatus::INVALID_ARGUMENT;
                }
                // SAFETY: out_language is non-null and writable for this callback.
                unsafe { out_language.write(std::ptr::from_ref(&self.language)) };
                ManjaStatus::OK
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

    fn derive_checks_tokens(&self) -> TokenStream {
        let struct_keyword = syn::token::Struct::default();
        quote! {
            #[allow(unused_imports)]
            use super::*;
        pub(super) #struct_keyword DeriveChecks;

        impl DeriveChecks {
            pub(super) fn copy<T: Copy>() {}

            pub(super) fn clone<T: Clone>() {}

            pub(super) fn debug<T: std::fmt::Debug>() {}

            pub(super) fn default<T: Default>() {}

            pub(super) fn eq<T: Eq>() {}

            pub(super) fn partial_eq<T: PartialEq>() {}
        }
        }
    }

    fn export_descriptor_tokens(&self) -> TokenStream {
        let struct_keyword = syn::token::Struct::default();
        quote! {
        pub(crate) #struct_keyword ExportDescriptor(pub(crate) ManjaPluginDescriptorV1);

        // SAFETY: the descriptor is immutable and only contains static pointers.
        unsafe impl Sync for ExportDescriptor {}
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

    fn conversion_tests_tokens(&self) -> TokenStream {
        let struct_keyword = syn::token::Struct::default();
        quote! {
            #[allow(unused_imports)]
            use super::*;
            use std::ffi::c_void;

            static GRAMMAR_MARKER: u8 = 15;

            pub(super) trait AbiErrorResult<T> {
                fn expect_abi_error(self, message: &str) -> AbiError;
            }

            impl<T> AbiErrorResult<T> for Result<T, AbiError> {
                fn expect_abi_error(self, message: &str) -> AbiError {
                    match self {
                        Ok(_) => panic!("{message}"),
                        Err(error) => error,
                    }
                }
            }

            pub(super) #struct_keyword ConvertFixtures;

            impl ConvertFixtures {
                pub(super) unsafe extern "C" fn activate(_host: *const ManjaHostApiV1) -> i32 {
                    ManjaStatus::OK
                }

                pub(super) unsafe extern "C" fn deactivate() -> i32 {
                    ManjaStatus::OK
                }

                pub(super) unsafe extern "C" fn get_grammar() -> *const c_void {
                    std::ptr::from_ref(&GRAMMAR_MARKER).cast::<c_void>()
                }

                pub(super) unsafe extern "C" fn get_grammar_null() -> *const c_void {
                    std::ptr::null()
                }

                pub(super) unsafe extern "C" fn create_session(
                    _instance: *mut c_void,
                    _host: *const ManjaHostApiV1,
                    _catalog: *const ManjaLanguageCatalogV1,
                    _document: u64,
                    _version: u64,
                    _out_session: *mut ManjaSession,
                ) -> i32 {
                    ManjaStatus::OK
                }

                pub(super) unsafe extern "C" fn apply_edit(
                    _instance: *mut c_void,
                    _session: ManjaSession,
                    _document: u64,
                    _delta: *const ManjaEditDeltaV1,
                ) -> i32 {
                    ManjaStatus::OK
                }

                pub(super) unsafe extern "C" fn highlight(
                    _instance: *mut c_void,
                    _session: ManjaSession,
                    _document: u64,
                    _version: u64,
                    _range: ManjaByteRange,
                    _sink: *const ManjaHighlightSinkV1,
                ) -> i32 {
                    ManjaStatus::OK
                }

                pub(super) unsafe extern "C" fn destroy_session(
                    _instance: *mut c_void,
                    _session: ManjaSession,
                ) {
                }

                pub(super) unsafe extern "C" fn document_length(
                    _instance: *mut c_void,
                    _document: u64,
                    _version: u64,
                    _out_length: *mut u64,
                ) -> i32 {
                    ManjaStatus::OK
                }

                pub(super) unsafe extern "C" fn document_read(
                    _instance: *mut c_void,
                    _document: u64,
                    _version: u64,
                    _offset: u64,
                    _buffer: *mut u8,
                    _capacity: usize,
                    _out_written: *mut usize,
                ) -> i32 {
                    ManjaStatus::OK
                }

                pub(super) fn plugin_descriptor() -> ManjaPluginDescriptorV1 {
                    ManjaPluginDescriptorV1::new(
                        ManjaString::from_text("demo.plugin"),
                        ManjaString::from_text("1.2.3"),
                        Some(Self::activate),
                        Some(Self::deactivate),
                    )
                }

                pub(super) fn language_descriptor(
                    extensions: &[ManjaString],
                    filenames: &[ManjaString],
                    brackets: &[ManjaBracketPairV1],
                ) -> ManjaLanguageDescriptorV1 {
                    let mut value = ManjaLanguageDescriptorV1::empty();
                    value.id = ManjaString::from_text("rust");
                    value.display_name = ManjaString::from_text("Rust");
                    value.extensions = if extensions.is_empty() {
                        std::ptr::null()
                    } else {
                        extensions.as_ptr()
                    };
                    value.extension_count = extensions.len();
                    value.filenames = if filenames.is_empty() {
                        std::ptr::null()
                    } else {
                        filenames.as_ptr()
                    };
                    value.filename_count = filenames.len();
                    value.line_comment = ManjaString::from_text("//");
                    value.block_comment_start = ManjaString::from_text("/*");
                    value.block_comment_end = ManjaString::from_text("*/");
                    value.brackets = if brackets.is_empty() {
                        std::ptr::null()
                    } else {
                        brackets.as_ptr()
                    };
                    value.bracket_count = brackets.len();
                    value.highlights_query = ManjaString::from_text("(identifier) @variable");
                    value.injections_query = ManjaString::from_text("(injection) @injection");
                    value.locals_query = ManjaString::from_text("(function) @local");
                    value.tags_query = ManjaString::from_text("(function) @tag");
                    value.grammar_abi_version = PluginAbi::GRAMMAR_ABI_VERSION;
                    value.get_grammar = Some(Self::get_grammar);
                    value
                }

                pub(super) fn syntax_service(instance: *mut c_void) -> ManjaSyntaxServiceV1 {
                    ManjaSyntaxServiceV1 {
                        struct_size: std::mem::size_of::<ManjaSyntaxServiceV1>() as u32,
                        abi_major: PluginAbi::MAJOR,
                        abi_minor: PluginAbi::MINOR,
                        instance,
                        create_session: Some(Self::create_session),
                        apply_edit: Some(Self::apply_edit),
                        highlight: Some(Self::highlight),
                        destroy_session: Some(Self::destroy_session),
                    }
                }

                pub(super) fn document_service(instance: *mut c_void) -> ManjaDocumentServiceV1 {
                    ManjaDocumentServiceV1 {
                        struct_size: std::mem::size_of::<ManjaDocumentServiceV1>() as u32,
                        abi_major: PluginAbi::MAJOR,
                        abi_minor: PluginAbi::MINOR,
                        instance,
                        length: Some(Self::document_length),
                        read: Some(Self::document_read),
                    }
                }

                pub(super) unsafe extern "C" fn language_service_descriptor(
                    _instance: *mut c_void,
                    out_language: *mut *const ManjaLanguageDescriptorV1,
                ) -> i32 {
                    if out_language.is_null() {
                        return ManjaStatus::INVALID_ARGUMENT;
                    }
                    // SAFETY: out_language is non-null and writable for this callback.
                    unsafe { out_language.write(std::ptr::null()) };
                    ManjaStatus::OK
                }

                pub(super) fn language_service(instance: *mut c_void) -> ManjaLanguageServiceV1 {
                    ManjaLanguageServiceV1 {
                        struct_size: std::mem::size_of::<ManjaLanguageServiceV1>() as u32,
                        abi_major: PluginAbi::MAJOR,
                        abi_minor: PluginAbi::MINOR,
                        instance,
                        descriptor: Some(Self::language_service_descriptor),
                    }
                }

                pub(super) fn valid_language() -> LanguageDescriptor {
                    let extensions = [
                        ManjaString::from_text("rs"),
                        ManjaString::from_text("toml"),
                    ];
                    let filenames = [ManjaString::from_text("Cargo.toml")];
                    let brackets = [
                        ManjaBracketPairV1 {
                            open: ManjaString::from_text("("),
                            close: ManjaString::from_text(")"),
                        },
                        ManjaBracketPairV1 {
                            open: ManjaString::from_text("["),
                            close: ManjaString::from_text("]"),
                        },
                    ];
                    let descriptor = Self::language_descriptor(
                        &extensions,
                        &filenames,
                        &brackets,
                    );
                    unsafe { ManjaLanguageDescriptorV1::to_rust(std::ptr::from_ref(&descriptor)) }
                        .expect("valid language descriptor")
                }
            }

            # [test]
            fn abi_error_status_and_plugin_context_map_variants() {
                let invalid = AbiError::Invalid {
                    plugin: None,
                    field: "field",
                    message: "bad".to_owned(),
                    status: ManjaStatus::LIMIT,
                };
                assert_eq!(invalid.status(), ManjaStatus::LIMIT);
                assert_eq!(
                    invalid.with_plugin("demo"),
                    AbiError::Invalid {
                        plugin: Some("demo".to_owned()),
                        field: "field",
                        message: "bad".to_owned(),
                        status: ManjaStatus::LIMIT,
                    }
                );
                for error in [
                    AbiError::Size {
                        target: "target",
                        expected: 1,
                        found: 2,
                    },
                    AbiError::Major {
                        target: "target",
                        expected: 1,
                        found: 2,
                    },
                    AbiError::Minor {
                        target: "target",
                        expected: 1,
                        found: 2,
                    },
                ] {
                    assert_eq!(error.status(), ManjaStatus::ABI_MISMATCH);
                    assert_eq!(error.clone().with_plugin("demo"), error);
                }
                let helper = AbiConvert::new();
                helper.destroy();
                assert_eq!(
                    AbiConvert::invalid("field", "message", ManjaStatus::LIMIT),
                    AbiError::Invalid {
                        plugin: None,
                        field: "field",
                        message: "message".to_owned(),
                        status: ManjaStatus::LIMIT,
                    }
                );
            }

            # [test]
            fn abi_convert_plugin_id_and_semver_rules_match_contract() {
                for value in ["demo", "a_b-c.d", "A1"] {
                    assert!(AbiConvert::valid_plugin_id(value), "expected valid id {value:?}");
                }
                for value in ["", "bad id", "bad/id", "é"] {
                    assert!(!AbiConvert::valid_plugin_id(value), "expected invalid id {value:?}");
                }
                for value in ["1.2.3", "0.0.0", "1.2.3-alpha.1", "1.2.3+build.5", "1.2.3-alpha+build"] {
                    assert!(AbiConvert::valid_semver(value), "expected valid semver {value:?}");
                }
                for value in ["", "1.2", "1.2.x", "1.2.3-", "1.2.3-!", "1.2.3/4"] {
                    assert!(!AbiConvert::valid_semver(value), "expected invalid semver {value:?}");
                }
            }

            # [test]
            fn abi_convert_string_and_array_helpers_enforce_limits_and_errors() {
                let valid = ManjaString::from_text("hello");
                assert_eq!(unsafe { AbiConvert::string("field", valid) }.expect("valid string"), "hello");
                assert_eq!(
                    unsafe { AbiConvert::string("field", ManjaString::empty()) }
                        .expect("empty string"),
                    ""
                );

                let null_nonzero = ManjaString {
                    data: std::ptr::null(),
                    len: 4,
                };
                let expected_invalid = AbiError::Invalid {
                    plugin: None,
                    field: "field",
                    message: format!(
                        "invalid UTF-8 or pointer (status {})",
                        ManjaStatus::INVALID_ARGUMENT
                    ),
                    status: ManjaStatus::INVALID_ARGUMENT,
                };
                assert_eq!(
                    unsafe { AbiConvert::string("field", null_nonzero) }.expect_abi_error("null string fails"),
                    expected_invalid
                );
                let invalid_utf8 = [0xff_u8];
                assert_eq!(
                    unsafe {
                        AbiConvert::string(
                            "field",
                            ManjaString::from_bytes(&invalid_utf8),
                        )
                    }.expect_abi_error("invalid UTF-8 fails"),
                    expected_invalid
                );
                let marker = [0_u8];
                let mut oversized = ManjaString::from_bytes(&marker);
                oversized.len = MAX_STRING_BYTES + 1;
                assert_eq!(
                    unsafe { AbiConvert::string("field", oversized) }.expect_abi_error("oversized string fails"),
                    AbiError::Invalid {
                        plugin: None,
                        field: "field",
                        message: format!(
                            "invalid UTF-8 or pointer (status {})",
                            ManjaStatus::LIMIT
                        ),
                        status: ManjaStatus::LIMIT,
                    }
                );

                assert!(
                    unsafe { AbiConvert::strings("field", std::ptr::null(), 0) }
                        .expect("empty strings")
                        .is_empty()
                );
                let values = [ManjaString::from_text("a"), ManjaString::from_text("b")];
                assert_eq!(
                    unsafe { AbiConvert::strings("field", values.as_ptr(), values.len()) }
                        .expect("strings"),
                    vec!["a".to_owned(), "b".to_owned()]
                );
                assert_eq!(
                    unsafe { AbiConvert::strings("field", std::ptr::null(), 1) }.expect_abi_error("null strings fail"),
                    expected_invalid
                );
                let many = [ManjaString::from_text("x")];
                assert_eq!(
                    unsafe {
                        AbiConvert::strings(
                            "field",
                            many.as_ptr(),
                            MAX_ARRAY_ITEMS + 1,
                        )
                    }.expect_abi_error("too many strings fail"),
                    AbiError::Invalid {
                        plugin: None,
                        field: "field",
                        message: format!(
                            "invalid UTF-8 or pointer (status {})",
                            ManjaStatus::LIMIT
                        ),
                        status: ManjaStatus::LIMIT,
                    }
                );
                let bad_values = [ManjaString {
                    data: std::ptr::null(),
                    len: 2,
                }];
                assert_eq!(
                    unsafe {
                        AbiConvert::strings("field", bad_values.as_ptr(), bad_values.len())
                    }.expect_abi_error("invalid array entry fails"),
                    expected_invalid
                );

                let pairs = [ManjaBracketPairV1 {
                    open: ManjaString::from_text("("),
                    close: ManjaString::from_text(")"),
                }];
                let converted = unsafe {
                    AbiConvert::structs("field", pairs.as_ptr(), pairs.len(), |pair| {
                        pair.to_rust()
                    })
                }
                .expect("struct array");
                assert_eq!(
                    converted,
                    vec![BracketPairInfo {
                        open: "(".to_owned(),
                        close: ")".to_owned(),
                    }]
                );
                assert!(
                    unsafe {
                        AbiConvert::structs(
                            "field",
                            std::ptr::null::<ManjaBracketPairV1>(),
                            0,
                            |pair| pair.to_rust(),
                        )
                    }
                    .expect("empty structs")
                    .is_empty()
                );
                assert_eq!(
                    unsafe {
                        AbiConvert::structs(
                            "field",
                            std::ptr::null::<ManjaBracketPairV1>(),
                            1,
                            |pair| pair.to_rust(),
                        )
                    }.expect_abi_error("null struct array fails"),
                    expected_invalid
                );
                assert_eq!(
                    unsafe {
                        AbiConvert::structs(
                            "field",
                            pairs.as_ptr(),
                            MAX_ARRAY_ITEMS + 1,
                            |pair| pair.to_rust(),
                        )
                    }.expect_abi_error("too many structs fail"),
                    AbiError::Invalid {
                        plugin: None,
                        field: "field",
                        message: format!(
                            "invalid UTF-8 or pointer (status {})",
                            ManjaStatus::LIMIT
                        ),
                        status: ManjaStatus::LIMIT,
                    }
                );
                let empty_pair = [ManjaBracketPairV1 {
                    open: ManjaString::empty(),
                    close: ManjaString::from_text(")"),
                }];
                assert_eq!(
                    unsafe {
                        AbiConvert::structs(
                            "field",
                            empty_pair.as_ptr(),
                            empty_pair.len(),
                            |pair| pair.to_rust(),
                        )
                    }.expect_abi_error("converter error propagates"),
                    AbiError::Invalid {
                        plugin: None,
                        field: "open",
                        message: "bracket open delimiter must not be empty".to_owned(),
                        status: ManjaStatus::INVALID_ARGUMENT,
                    }
                );
            }

            # [test]
            fn bracket_pair_to_rust_and_validate_errors() {
                let pair = ManjaBracketPairV1 {
                    open: ManjaString::from_text("{"),
                    close: ManjaString::from_text("}"),
                };
                let owned = unsafe { pair.to_rust() }.expect("bracket pair");
                assert_eq!(
                    owned,
                    BracketPairInfo {
                        open: "{".to_owned(),
                        close: "}".to_owned(),
                    }
                );
                owned.validate().expect("bracket pair validate");
                owned.require().expect("bracket pair require");

                let empty_open = ManjaBracketPairV1 {
                    open: ManjaString::empty(),
                    close: ManjaString::from_text(")"),
                };
                assert_eq!(
                    unsafe { empty_open.to_rust() }.expect_abi_error("empty open fails"),
                    AbiError::Invalid {
                        plugin: None,
                        field: "open",
                        message: "bracket open delimiter must not be empty".to_owned(),
                        status: ManjaStatus::INVALID_ARGUMENT,
                    }
                );
                let empty_close = ManjaBracketPairV1 {
                    open: ManjaString::from_text("("),
                    close: ManjaString::empty(),
                };
                assert_eq!(
                    unsafe { empty_close.to_rust() }.expect_abi_error("empty close fails"),
                    AbiError::Invalid {
                        plugin: None,
                        field: "close",
                        message: "bracket close delimiter must not be empty".to_owned(),
                        status: ManjaStatus::INVALID_ARGUMENT,
                    }
                );
                let bad_bytes = [0xff_u8];
                let invalid_utf8 = ManjaBracketPairV1 {
                    open: ManjaString::from_bytes(&bad_bytes),
                    close: ManjaString::from_text(")"),
                };
                assert_eq!(
                    unsafe { invalid_utf8.to_rust() }.expect_abi_error("invalid UTF-8 fails"),
                    AbiError::Invalid {
                        plugin: None,
                        field: "open",
                        message: format!(
                            "invalid UTF-8 or pointer (status {})",
                            ManjaStatus::INVALID_ARGUMENT
                        ),
                        status: ManjaStatus::INVALID_ARGUMENT,
                    }
                );
                let empty = BracketPairInfo {
                    open: String::new(),
                    close: String::new(),
                };
                assert_eq!(
                    empty.validate().expect_abi_error("empty pair validates"),
                    AbiError::Invalid {
                        plugin: None,
                        field: "open",
                        message: "bracket open delimiter must not be empty".to_owned(),
                        status: ManjaStatus::INVALID_ARGUMENT,
                    }
                );
            }

            # [test]
            fn plugin_to_rust_copies_valid_descriptor() {
                let descriptor = ConvertFixtures::plugin_descriptor();
                let owned = unsafe {
                    ManjaPluginDescriptorV1::to_rust(std::ptr::from_ref(&descriptor))
                }
                .expect("plugin descriptor");
                assert_eq!(owned.id, "demo.plugin");
                assert_eq!(owned.version, "1.2.3");
                assert!(owned.descriptor.activate.is_some());
                assert!(owned.descriptor.deactivate.is_some());
                assert_eq!(owned.descriptor.plugin_id.to_str(), Some("demo.plugin"));
                owned.validate().expect("plugin validate");
                owned.require().expect("plugin require");
            }

            # [test]
            fn plugin_to_rust_header_errors_map_size_and_versions() {
                let expected_size = std::mem::size_of::<ManjaPluginDescriptorV1>() as u32;
                assert_eq!(
                    unsafe { ManjaPluginDescriptorV1::to_rust(std::ptr::null()) }.expect_abi_error("null plugin descriptor fails"),
                    AbiError::Invalid {
                        plugin: None,
                        field: "descriptor",
                        message: "plugin descriptor pointer must not be null".to_owned(),
                        status: ManjaStatus::INVALID_ARGUMENT,
                    }
                );

                let mut descriptor = ConvertFixtures::plugin_descriptor();
                descriptor.struct_size -= 4;
                assert_eq!(
                    unsafe {
                        ManjaPluginDescriptorV1::to_rust(std::ptr::from_ref(&descriptor))
                    }.expect_abi_error("size mismatch fails"),
                    AbiError::Size {
                        target: "plugin descriptor",
                        expected: expected_size,
                        found: expected_size - 4,
                    }
                );

                let mut descriptor = ConvertFixtures::plugin_descriptor();
                descriptor.abi_major = PluginAbi::MAJOR + 1;
                descriptor.abi_minor = PluginAbi::MINOR + 1;
                assert_eq!(
                    unsafe {
                        ManjaPluginDescriptorV1::to_rust(std::ptr::from_ref(&descriptor))
                    }.expect_abi_error("major mismatch fails"),
                    AbiError::Major {
                        target: "plugin descriptor",
                        expected: PluginAbi::MAJOR,
                        found: PluginAbi::MAJOR + 1,
                    }
                );

                let mut descriptor = ConvertFixtures::plugin_descriptor();
                descriptor.abi_minor = PluginAbi::MINOR + 1;
                assert_eq!(
                    unsafe {
                        ManjaPluginDescriptorV1::to_rust(std::ptr::from_ref(&descriptor))
                    }.expect_abi_error("minor mismatch fails"),
                    AbiError::Minor {
                        target: "plugin descriptor",
                        expected: PluginAbi::MINOR,
                        found: PluginAbi::MINOR + 1,
                    }
                );
            }

            # [test]
            fn plugin_to_rust_validation_and_require_errors_keep_plugin_context() {
                let invalid_utf8_bytes = [0xff_u8];
                let mut descriptor = ConvertFixtures::plugin_descriptor();
                descriptor.plugin_id = ManjaString::from_bytes(&invalid_utf8_bytes);
                assert_eq!(
                    unsafe {
                        ManjaPluginDescriptorV1::to_rust(std::ptr::from_ref(&descriptor))
                    }.expect_abi_error("invalid plugin_id UTF-8 fails"),
                    AbiError::Invalid {
                        plugin: None,
                        field: "plugin_id",
                        message: format!(
                            "invalid UTF-8 or pointer (status {})",
                            ManjaStatus::INVALID_ARGUMENT
                        ),
                        status: ManjaStatus::INVALID_ARGUMENT,
                    }
                );

                let mut descriptor = ConvertFixtures::plugin_descriptor();
                descriptor.plugin_id = ManjaString::from_text("bad id");
                assert_eq!(
                    unsafe {
                        ManjaPluginDescriptorV1::to_rust(std::ptr::from_ref(&descriptor))
                    }.expect_abi_error("invalid plugin_id fails"),
                    AbiError::Invalid {
                        plugin: None,
                        field: "plugin_id",
                        message: "invalid plugin id \"bad id\"".to_owned(),
                        status: ManjaStatus::INVALID_ARGUMENT,
                    }
                );

                let mut descriptor = ConvertFixtures::plugin_descriptor();
                descriptor.version = ManjaString::from_bytes(&invalid_utf8_bytes);
                assert_eq!(
                    unsafe {
                        ManjaPluginDescriptorV1::to_rust(std::ptr::from_ref(&descriptor))
                    }.expect_abi_error("invalid version UTF-8 fails"),
                    AbiError::Invalid {
                        plugin: Some("demo.plugin".to_owned()),
                        field: "version",
                        message: format!(
                            "invalid UTF-8 or pointer (status {})",
                            ManjaStatus::INVALID_ARGUMENT
                        ),
                        status: ManjaStatus::INVALID_ARGUMENT,
                    }
                );

                let mut descriptor = ConvertFixtures::plugin_descriptor();
                descriptor.version = ManjaString::from_text("not-semver");
                assert_eq!(
                    unsafe {
                        ManjaPluginDescriptorV1::to_rust(std::ptr::from_ref(&descriptor))
                    }.expect_abi_error("invalid semver fails"),
                    AbiError::Invalid {
                        plugin: Some("demo.plugin".to_owned()),
                        field: "version",
                        message: "invalid plugin version \"not-semver\"".to_owned(),
                        status: ManjaStatus::INVALID_ARGUMENT,
                    }
                );

                let mut descriptor = ConvertFixtures::plugin_descriptor();
                descriptor.activate = None;
                assert_eq!(
                    unsafe {
                        ManjaPluginDescriptorV1::to_rust(std::ptr::from_ref(&descriptor))
                    }.expect_abi_error("missing activate fails"),
                    AbiError::Invalid {
                        plugin: Some("demo.plugin".to_owned()),
                        field: "activate",
                        message: "activate function pointer must not be null".to_owned(),
                        status: ManjaStatus::INVALID_ARGUMENT,
                    }
                );

                let descriptor = ConvertFixtures::plugin_descriptor();
                let mut owned = unsafe {
                    ManjaPluginDescriptorV1::to_rust(std::ptr::from_ref(&descriptor))
                }
                .expect("plugin descriptor");
                owned.version = "bad".to_owned();
                assert_eq!(
                    owned.validate().expect_abi_error("owned validation fails"),
                    AbiError::Invalid {
                        plugin: Some("demo.plugin".to_owned()),
                        field: "version",
                        message: "invalid plugin version \"bad\"".to_owned(),
                        status: ManjaStatus::INVALID_ARGUMENT,
                    }
                );
                owned.descriptor.activate = None;
                assert_eq!(
                    owned.require().expect_abi_error("owned require fails"),
                    AbiError::Invalid {
                        plugin: Some("demo.plugin".to_owned()),
                        field: "activate",
                        message: "activate function pointer must not be null".to_owned(),
                        status: ManjaStatus::INVALID_ARGUMENT,
                    }
                );
            }

            # [test]
            fn language_to_rust_copies_metadata_and_brackets() {
                let extensions = [
                    ManjaString::from_text("rs"),
                    ManjaString::from_text("toml"),
                ];
                let filenames = [ManjaString::from_text("Cargo.toml")];
                let brackets = [
                    ManjaBracketPairV1 {
                        open: ManjaString::from_text("("),
                        close: ManjaString::from_text(")"),
                    },
                    ManjaBracketPairV1 {
                        open: ManjaString::from_text("["),
                        close: ManjaString::from_text("]"),
                    },
                ];
                let descriptor = ConvertFixtures::language_descriptor(
                    &extensions,
                    &filenames,
                    &brackets,
                );
                let owned = unsafe {
                    ManjaLanguageDescriptorV1::to_rust(std::ptr::from_ref(&descriptor))
                }
                .expect("language descriptor");
                assert_eq!(owned.id, "rust");
                assert_eq!(owned.display_name, "Rust");
                assert_eq!(owned.extensions, vec!["rs".to_owned(), "toml".to_owned()]);
                assert_eq!(owned.filenames, vec!["Cargo.toml".to_owned()]);
                assert_eq!(owned.line_comment, "//");
                assert_eq!(owned.block_comment_start, "/*");
                assert_eq!(owned.block_comment_end, "*/");
                assert_eq!(
                    owned.brackets,
                    vec![
                        BracketPairInfo {
                            open: "(".to_owned(),
                            close: ")".to_owned(),
                        },
                        BracketPairInfo {
                            open: "[".to_owned(),
                            close: "]".to_owned(),
                        },
                    ]
                );
                assert_eq!(owned.highlights_query, "(identifier) @variable");
                assert_eq!(owned.injections_query, "(injection) @injection");
                assert_eq!(owned.locals_query, "(function) @local");
                assert_eq!(owned.tags_query, "(function) @tag");
                assert_eq!(owned.grammar_abi_version, PluginAbi::GRAMMAR_ABI_VERSION);
                assert!(owned.get_grammar.is_some());
                owned.validate().expect("language validate");
                owned.require().expect("language require");
            }

            # [test]
            fn language_to_rust_header_errors_map_size_and_versions() {
                let expected_size = std::mem::size_of::<ManjaLanguageDescriptorV1>() as u32;
                assert_eq!(
                    unsafe { ManjaLanguageDescriptorV1::to_rust(std::ptr::null()) }.expect_abi_error("null language descriptor fails"),
                    AbiError::Invalid {
                        plugin: None,
                        field: "descriptor",
                        message: "language descriptor pointer must not be null".to_owned(),
                        status: ManjaStatus::INVALID_ARGUMENT,
                    }
                );

                let mut descriptor = ManjaLanguageDescriptorV1::empty();
                descriptor.struct_size -= 4;
                assert_eq!(
                    unsafe {
                        ManjaLanguageDescriptorV1::to_rust(std::ptr::from_ref(&descriptor))
                    }.expect_abi_error("size mismatch fails"),
                    AbiError::Size {
                        target: "language descriptor",
                        expected: expected_size,
                        found: expected_size - 4,
                    }
                );

                let mut descriptor = ManjaLanguageDescriptorV1::empty();
                descriptor.abi_major = PluginAbi::MAJOR + 1;
                assert_eq!(
                    unsafe {
                        ManjaLanguageDescriptorV1::to_rust(std::ptr::from_ref(&descriptor))
                    }.expect_abi_error("major mismatch fails"),
                    AbiError::Major {
                        target: "language descriptor",
                        expected: PluginAbi::MAJOR,
                        found: PluginAbi::MAJOR + 1,
                    }
                );

                let mut descriptor = ManjaLanguageDescriptorV1::empty();
                descriptor.abi_minor = PluginAbi::MINOR + 1;
                assert_eq!(
                    unsafe {
                        ManjaLanguageDescriptorV1::to_rust(std::ptr::from_ref(&descriptor))
                    }.expect_abi_error("minor mismatch fails"),
                    AbiError::Minor {
                        target: "language descriptor",
                        expected: PluginAbi::MINOR,
                        found: PluginAbi::MINOR + 1,
                    }
                );
            }

            # [test]
            fn language_validate_and_require_cover_every_rule() {
                let valid = ConvertFixtures::valid_language();
                valid.validate().expect("valid language validate");
                valid.require().expect("valid language require");

                let mut bad = valid.clone();
                bad.id = "bad id".to_owned();
                assert_eq!(
                    bad.validate().expect_abi_error("invalid language id"),
                    AbiError::Invalid {
                        plugin: None,
                        field: "id",
                        message: "invalid plugin id \"bad id\"".to_owned(),
                        status: ManjaStatus::INVALID_ARGUMENT,
                    }
                );

                let mut bad = valid.clone();
                bad.display_name.clear();
                assert_eq!(
                    bad.validate().expect_abi_error("empty display name"),
                    AbiError::Invalid {
                        plugin: None,
                        field: "display_name",
                        message: "language display name must not be empty".to_owned(),
                        status: ManjaStatus::INVALID_ARGUMENT,
                    }
                );

                for extension in ["", ".rs", "a/b"] {
                    let mut bad = valid.clone();
                    bad.extensions = vec![extension.to_owned()];
                    assert_eq!(
                        bad.validate().expect_abi_error("invalid extension"),
                        AbiError::Invalid {
                            plugin: None,
                            field: "extensions",
                            message: "extensions contains an invalid extension".to_owned(),
                            status: ManjaStatus::INVALID_ARGUMENT,
                        }
                    );
                }

                let mut bad = valid.clone();
                bad.filenames = vec![String::new()];
                assert_eq!(
                    bad.validate().expect_abi_error("empty filename"),
                    AbiError::Invalid {
                        plugin: None,
                        field: "filenames",
                        message: "filenames entries must not be empty".to_owned(),
                        status: ManjaStatus::INVALID_ARGUMENT,
                    }
                );

                let mut bad = valid.clone();
                bad.brackets = vec![BracketPairInfo {
                    open: String::new(),
                    close: ")".to_owned(),
                }];
                assert_eq!(
                    bad.validate().expect_abi_error("empty bracket"),
                    AbiError::Invalid {
                        plugin: None,
                        field: "brackets",
                        message:
                            "brackets pairs must have non-empty open and close delimiters"
                                .to_owned(),
                        status: ManjaStatus::INVALID_ARGUMENT,
                    }
                );

                for version in [0_u32, 12, 16] {
                    let mut bad = valid.clone();
                    bad.grammar_abi_version = version;
                    assert_eq!(
                        bad.validate().expect_abi_error("unsupported grammar ABI"),
                        AbiError::Invalid {
                            plugin: None,
                            field: "grammar_abi_version",
                            message: "grammar ABI version is not supported".to_owned(),
                            status: ManjaStatus::ABI_MISMATCH,
                        }
                    );
                }
                let mut supported = valid.clone();
                supported.grammar_abi_version = 13;
                supported.validate().expect("grammar ABI lower bound");
                supported.grammar_abi_version = 15;
                supported.validate().expect("grammar ABI upper bound");

                let mut missing = valid.clone();
                missing.get_grammar = None;
                missing.validate().expect("validate ignores absent grammar");
                assert_eq!(
                    missing.require().expect_abi_error("missing grammar callback"),
                    AbiError::Invalid {
                        plugin: None,
                        field: "get_grammar",
                        message: "get_grammar function pointer must not be null".to_owned(),
                        status: ManjaStatus::INVALID_ARGUMENT,
                    }
                );

                let mut null_grammar = valid;
                null_grammar.get_grammar = Some(ConvertFixtures::get_grammar_null);
                assert_eq!(
                    null_grammar.require().expect_abi_error("null grammar pointer"),
                    AbiError::Invalid {
                        plugin: None,
                        field: "get_grammar",
                        message: "get_grammar must return a non-null pointer".to_owned(),
                        status: ManjaStatus::INVALID_ARGUMENT,
                    }
                );
            }

            # [test]
            fn language_to_rust_copy_errors_cover_strings_arrays_and_grammar() {
                let invalid_utf8_bytes = [0xff_u8];
                let mut descriptor = ManjaLanguageDescriptorV1::empty();
                descriptor.id = ManjaString::from_bytes(&invalid_utf8_bytes);
                assert_eq!(
                    unsafe {
                        ManjaLanguageDescriptorV1::to_rust(std::ptr::from_ref(&descriptor))
                    }.expect_abi_error("invalid language id UTF-8"),
                    AbiError::Invalid {
                        plugin: None,
                        field: "id",
                        message: format!(
                            "invalid UTF-8 or pointer (status {})",
                            ManjaStatus::INVALID_ARGUMENT
                        ),
                        status: ManjaStatus::INVALID_ARGUMENT,
                    }
                );

                let mut descriptor = ManjaLanguageDescriptorV1::empty();
                descriptor.display_name = ManjaString {
                    data: std::ptr::null(),
                    len: 3,
                };
                assert_eq!(
                    unsafe {
                        ManjaLanguageDescriptorV1::to_rust(std::ptr::from_ref(&descriptor))
                    }.expect_abi_error("null display name"),
                    AbiError::Invalid {
                        plugin: None,
                        field: "display_name",
                        message: format!(
                            "invalid UTF-8 or pointer (status {})",
                            ManjaStatus::INVALID_ARGUMENT
                        ),
                        status: ManjaStatus::INVALID_ARGUMENT,
                    }
                );

                let mut descriptor = ManjaLanguageDescriptorV1::empty();
                descriptor.extensions = std::ptr::null();
                descriptor.extension_count = 1;
                assert_eq!(
                    unsafe {
                        ManjaLanguageDescriptorV1::to_rust(std::ptr::from_ref(&descriptor))
                    }.expect_abi_error("null extensions"),
                    AbiError::Invalid {
                        plugin: None,
                        field: "extensions",
                        message: format!(
                            "invalid UTF-8 or pointer (status {})",
                            ManjaStatus::INVALID_ARGUMENT
                        ),
                        status: ManjaStatus::INVALID_ARGUMENT,
                    }
                );

                let extension = [ManjaString::from_text("rs")];
                let mut descriptor = ManjaLanguageDescriptorV1::empty();
                descriptor.extensions = extension.as_ptr();
                descriptor.extension_count = MAX_ARRAY_ITEMS + 1;
                assert_eq!(
                    unsafe {
                        ManjaLanguageDescriptorV1::to_rust(std::ptr::from_ref(&descriptor))
                    }.expect_abi_error("too many extensions"),
                    AbiError::Invalid {
                        plugin: None,
                        field: "extensions",
                        message: format!(
                            "invalid UTF-8 or pointer (status {})",
                            ManjaStatus::LIMIT
                        ),
                        status: ManjaStatus::LIMIT,
                    }
                );

                let pairs = [ManjaBracketPairV1 {
                    open: ManjaString::from_text("("),
                    close: ManjaString::from_text(")"),
                }];
                let mut descriptor = ManjaLanguageDescriptorV1::empty();
                descriptor.brackets = pairs.as_ptr();
                descriptor.bracket_count = MAX_ARRAY_ITEMS + 1;
                assert_eq!(
                    unsafe {
                        ManjaLanguageDescriptorV1::to_rust(std::ptr::from_ref(&descriptor))
                    }.expect_abi_error("too many brackets"),
                    AbiError::Invalid {
                        plugin: None,
                        field: "brackets",
                        message: format!(
                            "invalid UTF-8 or pointer (status {})",
                            ManjaStatus::LIMIT
                        ),
                        status: ManjaStatus::LIMIT,
                    }
                );

                let empty_pairs = [ManjaBracketPairV1 {
                    open: ManjaString::empty(),
                    close: ManjaString::from_text(")"),
                }];
                let mut descriptor = ManjaLanguageDescriptorV1::empty();
                descriptor.brackets = empty_pairs.as_ptr();
                descriptor.bracket_count = empty_pairs.len();
                assert_eq!(
                    unsafe {
                        ManjaLanguageDescriptorV1::to_rust(std::ptr::from_ref(&descriptor))
                    }.expect_abi_error("empty bracket in language"),
                    AbiError::Invalid {
                        plugin: None,
                        field: "open",
                        message: "bracket open delimiter must not be empty".to_owned(),
                        status: ManjaStatus::INVALID_ARGUMENT,
                    }
                );

                let mut descriptor = ManjaLanguageDescriptorV1::empty();
                descriptor.id = ManjaString::from_text("rust");
                descriptor.display_name = ManjaString::from_text("Rust");
                descriptor.grammar_abi_version = 12;
                descriptor.get_grammar = Some(ConvertFixtures::get_grammar);
                assert_eq!(
                    unsafe {
                        ManjaLanguageDescriptorV1::to_rust(std::ptr::from_ref(&descriptor))
                    }.expect_abi_error("bad grammar ABI via to_rust"),
                    AbiError::Invalid {
                        plugin: None,
                        field: "grammar_abi_version",
                        message: "grammar ABI version is not supported".to_owned(),
                        status: ManjaStatus::ABI_MISMATCH,
                    }
                );
            }

            # [test]
            fn syntax_service_to_rust_copies_callbacks_and_validates_requirements() {
                let marker = 7_u8;
                let instance = std::ptr::from_ref(&marker).cast_mut().cast::<c_void>();
                let descriptor = ConvertFixtures::syntax_service(instance);
                let owned = unsafe {
                    ManjaSyntaxServiceV1::to_rust(std::ptr::from_ref(&descriptor))
                }
                .expect("syntax service");
                assert_eq!(owned.instance, instance);
                assert!(owned.create_session.is_some());
                assert!(owned.apply_edit.is_some());
                assert!(owned.highlight.is_some());
                assert!(owned.destroy_session.is_some());
                owned.validate().expect("syntax validate");
                owned.require().expect("syntax require");
            }

            # [test]
            fn syntax_service_to_rust_header_and_require_errors() {
                let expected_size = std::mem::size_of::<ManjaSyntaxServiceV1>() as u32;
                assert_eq!(
                    unsafe { ManjaSyntaxServiceV1::to_rust(std::ptr::null()) }.expect_abi_error("null syntax service fails"),
                    AbiError::Invalid {
                        plugin: None,
                        field: "descriptor",
                        message: "syntax service pointer must not be null".to_owned(),
                        status: ManjaStatus::INVALID_ARGUMENT,
                    }
                );

                let mut descriptor = ConvertFixtures::syntax_service(std::ptr::null_mut());
                descriptor.struct_size -= 4;
                assert_eq!(
                    unsafe {
                        ManjaSyntaxServiceV1::to_rust(std::ptr::from_ref(&descriptor))
                    }.expect_abi_error("size mismatch fails"),
                    AbiError::Size {
                        target: "syntax service",
                        expected: expected_size,
                        found: expected_size - 4,
                    }
                );

                let mut descriptor = ConvertFixtures::syntax_service(std::ptr::null_mut());
                descriptor.abi_major = PluginAbi::MAJOR + 1;
                assert_eq!(
                    unsafe {
                        ManjaSyntaxServiceV1::to_rust(std::ptr::from_ref(&descriptor))
                    }.expect_abi_error("major mismatch fails"),
                    AbiError::Major {
                        target: "syntax service",
                        expected: PluginAbi::MAJOR,
                        found: PluginAbi::MAJOR + 1,
                    }
                );

                let mut descriptor = ConvertFixtures::syntax_service(std::ptr::null_mut());
                descriptor.abi_minor = PluginAbi::MINOR + 1;
                assert_eq!(
                    unsafe {
                        ManjaSyntaxServiceV1::to_rust(std::ptr::from_ref(&descriptor))
                    }.expect_abi_error("minor mismatch fails"),
                    AbiError::Minor {
                        target: "syntax service",
                        expected: PluginAbi::MINOR,
                        found: PluginAbi::MINOR + 1,
                    }
                );

                let mut descriptor = ConvertFixtures::syntax_service(std::ptr::null_mut());
                descriptor.create_session = None;
                assert_eq!(
                    unsafe {
                        ManjaSyntaxServiceV1::to_rust(std::ptr::from_ref(&descriptor))
                    }.expect_abi_error("missing create_session fails"),
                    AbiError::Invalid {
                        plugin: None,
                        field: "create_session",
                        message: "create_session function pointer must not be null".to_owned(),
                        status: ManjaStatus::INVALID_ARGUMENT,
                    }
                );

                let mut descriptor = ConvertFixtures::syntax_service(std::ptr::null_mut());
                descriptor.apply_edit = None;
                assert_eq!(
                    unsafe {
                        ManjaSyntaxServiceV1::to_rust(std::ptr::from_ref(&descriptor))
                    }.expect_abi_error("missing apply_edit fails"),
                    AbiError::Invalid {
                        plugin: None,
                        field: "apply_edit",
                        message: "apply_edit function pointer must not be null".to_owned(),
                        status: ManjaStatus::INVALID_ARGUMENT,
                    }
                );

                let mut descriptor = ConvertFixtures::syntax_service(std::ptr::null_mut());
                descriptor.highlight = None;
                assert_eq!(
                    unsafe {
                        ManjaSyntaxServiceV1::to_rust(std::ptr::from_ref(&descriptor))
                    }.expect_abi_error("missing highlight fails"),
                    AbiError::Invalid {
                        plugin: None,
                        field: "highlight",
                        message: "highlight function pointer must not be null".to_owned(),
                        status: ManjaStatus::INVALID_ARGUMENT,
                    }
                );

                let mut descriptor = ConvertFixtures::syntax_service(std::ptr::null_mut());
                descriptor.destroy_session = None;
                assert_eq!(
                    unsafe {
                        ManjaSyntaxServiceV1::to_rust(std::ptr::from_ref(&descriptor))
                    }.expect_abi_error("missing destroy_session fails"),
                    AbiError::Invalid {
                        plugin: None,
                        field: "destroy_session",
                        message: "destroy_session function pointer must not be null".to_owned(),
                        status: ManjaStatus::INVALID_ARGUMENT,
                    }
                );
            }

            # [test]
            fn document_service_to_rust_copies_callbacks_and_validates_requirements() {
                let marker = 9_u8;
                let instance = std::ptr::from_ref(&marker).cast_mut().cast::<c_void>();
                let descriptor = ConvertFixtures::document_service(instance);
                let owned = unsafe {
                    ManjaDocumentServiceV1::to_rust(std::ptr::from_ref(&descriptor))
                }
                .expect("document service");
                assert_eq!(owned.instance, instance);
                assert!(owned.length.is_some());
                assert!(owned.read.is_some());
                owned.validate().expect("document validate");
                owned.require().expect("document require");

                let mut missing_length = owned;
                missing_length.length = None;
                assert_eq!(
                    missing_length.require().expect_abi_error("missing length fails"),
                    AbiError::Invalid {
                        plugin: None,
                        field: "length",
                        message: "length function pointer must not be null".to_owned(),
                        status: ManjaStatus::INVALID_ARGUMENT,
                    }
                );

                let mut missing_read = owned;
                missing_read.read = None;
                assert_eq!(
                    missing_read.require().expect_abi_error("missing read fails"),
                    AbiError::Invalid {
                        plugin: None,
                        field: "read",
                        message: "read function pointer must not be null".to_owned(),
                        status: ManjaStatus::INVALID_ARGUMENT,
                    }
                );
            }

            # [test]
            fn document_service_to_rust_header_and_require_errors() {
                let expected_size = std::mem::size_of::<ManjaDocumentServiceV1>() as u32;
                assert_eq!(
                    unsafe { ManjaDocumentServiceV1::to_rust(std::ptr::null()) }.expect_abi_error("null document service fails"),
                    AbiError::Invalid {
                        plugin: None,
                        field: "descriptor",
                        message: "document service pointer must not be null".to_owned(),
                        status: ManjaStatus::INVALID_ARGUMENT,
                    }
                );

                let mut descriptor = ConvertFixtures::document_service(std::ptr::null_mut());
                descriptor.struct_size -= 4;
                let size_error = unsafe {
                    ManjaDocumentServiceV1::to_rust(std::ptr::from_ref(&descriptor))
                }
                .expect_abi_error("size mismatch fails");
                assert_eq!(size_error.status(), ManjaStatus::ABI_MISMATCH);
                assert_eq!(
                    size_error,
                    AbiError::Size {
                        target: "document service",
                        expected: expected_size,
                        found: expected_size - 4,
                    }
                );

                let mut descriptor = ConvertFixtures::document_service(std::ptr::null_mut());
                descriptor.abi_major = PluginAbi::MAJOR + 1;
                let major_error = unsafe {
                    ManjaDocumentServiceV1::to_rust(std::ptr::from_ref(&descriptor))
                }
                .expect_abi_error("major mismatch fails");
                assert_eq!(major_error.status(), ManjaStatus::ABI_MISMATCH);
                assert_eq!(
                    major_error,
                    AbiError::Major {
                        target: "document service",
                        expected: PluginAbi::MAJOR,
                        found: PluginAbi::MAJOR + 1,
                    }
                );

                let mut descriptor = ConvertFixtures::document_service(std::ptr::null_mut());
                descriptor.abi_minor = PluginAbi::MINOR + 1;
                let minor_error = unsafe {
                    ManjaDocumentServiceV1::to_rust(std::ptr::from_ref(&descriptor))
                }
                .expect_abi_error("minor mismatch fails");
                assert_eq!(minor_error.status(), ManjaStatus::ABI_MISMATCH);
                assert_eq!(
                    minor_error,
                    AbiError::Minor {
                        target: "document service",
                        expected: PluginAbi::MINOR,
                        found: PluginAbi::MINOR + 1,
                    }
                );

                let mut descriptor = ConvertFixtures::document_service(std::ptr::null_mut());
                descriptor.length = None;
                assert_eq!(
                    unsafe {
                        ManjaDocumentServiceV1::to_rust(std::ptr::from_ref(&descriptor))
                    }.expect_abi_error("missing length fails"),
                    AbiError::Invalid {
                        plugin: None,
                        field: "length",
                        message: "length function pointer must not be null".to_owned(),
                        status: ManjaStatus::INVALID_ARGUMENT,
                    }
                );

                let mut descriptor = ConvertFixtures::document_service(std::ptr::null_mut());
                descriptor.read = None;
                assert_eq!(
                    unsafe {
                        ManjaDocumentServiceV1::to_rust(std::ptr::from_ref(&descriptor))
                    }.expect_abi_error("missing read fails"),
                    AbiError::Invalid {
                        plugin: None,
                        field: "read",
                        message: "read function pointer must not be null".to_owned(),
                        status: ManjaStatus::INVALID_ARGUMENT,
                    }
                );
            }

            # [test]
            fn language_service_to_rust_copies_callback_and_validates_requirement() {
                let marker = 11_u8;
                let instance = std::ptr::from_ref(&marker).cast_mut().cast::<c_void>();
                let descriptor = ConvertFixtures::language_service(instance);
                let owned = unsafe {
                    ManjaLanguageServiceV1::to_rust(std::ptr::from_ref(&descriptor))
                }
                .expect("language service");
                assert_eq!(owned.instance, instance);
                assert!(owned.descriptor.is_some());
                owned.validate().expect("language validate");
                owned.require().expect("language require");

                let mut missing = owned;
                missing.descriptor = None;
                assert_eq!(
                    missing.require().expect_abi_error("missing descriptor fails"),
                    AbiError::Invalid {
                        plugin: None,
                        field: "descriptor",
                        message: "descriptor function pointer must not be null".to_owned(),
                        status: ManjaStatus::INVALID_ARGUMENT,
                    }
                );
            }

            # [test]
            fn language_service_to_rust_header_and_require_errors() {
                let expected_size = std::mem::size_of::<ManjaLanguageServiceV1>() as u32;
                assert_eq!(
                    unsafe { ManjaLanguageServiceV1::to_rust(std::ptr::null()) }
                        .expect_abi_error("null language service fails"),
                    AbiError::Invalid {
                        plugin: None,
                        field: "descriptor",
                        message: "language service pointer must not be null".to_owned(),
                        status: ManjaStatus::INVALID_ARGUMENT,
                    }
                );

                let mut descriptor = ConvertFixtures::language_service(std::ptr::null_mut());
                descriptor.struct_size -= 4;
                assert_eq!(
                    unsafe {
                        ManjaLanguageServiceV1::to_rust(std::ptr::from_ref(&descriptor))
                    }
                    .expect_abi_error("size mismatch fails"),
                    AbiError::Size {
                        target: "language service",
                        expected: expected_size,
                        found: expected_size - 4,
                    }
                );

                let mut descriptor = ConvertFixtures::language_service(std::ptr::null_mut());
                descriptor.abi_major = PluginAbi::MAJOR + 1;
                assert_eq!(
                    unsafe {
                        ManjaLanguageServiceV1::to_rust(std::ptr::from_ref(&descriptor))
                    }
                    .expect_abi_error("major mismatch fails"),
                    AbiError::Major {
                        target: "language service",
                        expected: PluginAbi::MAJOR,
                        found: PluginAbi::MAJOR + 1,
                    }
                );

                let mut descriptor = ConvertFixtures::language_service(std::ptr::null_mut());
                descriptor.abi_minor = PluginAbi::MINOR + 1;
                assert_eq!(
                    unsafe {
                        ManjaLanguageServiceV1::to_rust(std::ptr::from_ref(&descriptor))
                    }
                    .expect_abi_error("minor mismatch fails"),
                    AbiError::Minor {
                        target: "language service",
                        expected: PluginAbi::MINOR,
                        found: PluginAbi::MINOR + 1,
                    }
                );

                let mut descriptor = ConvertFixtures::language_service(std::ptr::null_mut());
                descriptor.descriptor = None;
                assert_eq!(
                    unsafe {
                        ManjaLanguageServiceV1::to_rust(std::ptr::from_ref(&descriptor))
                    }
                    .expect_abi_error("missing descriptor fails"),
                    AbiError::Invalid {
                        plugin: None,
                        field: "descriptor",
                        message: "descriptor function pointer must not be null".to_owned(),
                        status: ManjaStatus::INVALID_ARGUMENT,
                    }
                );
            }
        }
    }
}

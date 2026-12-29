use std::ffi::c_void;
use std::mem::size_of;
use std::ptr;

use abi::{
    ManjaHostApiV1, ManjaLanguageDescriptorV1, ManjaLanguageServiceV1, ManjaStatus, ManjaString,
    PluginAbi,
};

use crate::QuerySource;

pub(crate) struct MockHost {
    pub(crate) registered: Option<ManjaLanguageServiceV1>,
    pub(crate) register_status: i32,
    pub(crate) register_calls: usize,
}

impl MockHost {
    pub(crate) fn new() -> Self {
        Self {
            registered: None,
            register_status: ManjaStatus::OK,
            register_calls: 0,
        }
    }

    unsafe extern "C" fn register_language_service(
        host: *mut c_void,
        service: *const ManjaLanguageServiceV1,
    ) -> i32 {
        if host.is_null() || service.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        // SAFETY: callers pass a live `MockHost` pointer and readable vtable.
        let host = unsafe { &mut *host.cast::<MockHost>() };
        // SAFETY: `service` is non-null and points to a readable vtable.
        host.registered = Some(unsafe { *service });
        host.register_calls += 1;
        host.register_status
    }

    pub(crate) fn api(&mut self) -> ManjaHostApiV1 {
        ManjaHostApiV1 {
            struct_size: size_of::<ManjaHostApiV1>() as u32,
            abi_major: PluginAbi::MAJOR,
            abi_minor: PluginAbi::MINOR,
            host: ptr::from_mut(self).cast(),
            log: None,
            register_syntax_service: None,
            document_length: None,
            document_read: None,
            register_document_service: None,
            register_language_service: Some(Self::register_language_service),
        }
    }
}

pub(crate) struct TestView;

impl TestView {
    pub(crate) fn strings(pointer: *const ManjaString, count: usize) -> Vec<String> {
        assert!(count == 0 || !pointer.is_null());
        if count == 0 {
            return Vec::new();
        }
        // SAFETY: descriptors point at static arrays of `count` strings.
        let values = unsafe { std::slice::from_raw_parts(pointer, count) };
        values
            .iter()
            .map(|value| {
                value
                    .to_str()
                    .expect("descriptor string is valid UTF-8")
                    .to_owned()
            })
            .collect()
    }

    pub(crate) fn extensions(descriptor: &ManjaLanguageDescriptorV1) -> Vec<String> {
        Self::strings(descriptor.extensions, descriptor.extension_count)
    }

    pub(crate) fn filenames(descriptor: &ManjaLanguageDescriptorV1) -> Vec<String> {
        Self::strings(descriptor.filenames, descriptor.filename_count)
    }

    pub(crate) fn brackets(descriptor: &ManjaLanguageDescriptorV1) -> Vec<(String, String)> {
        assert!(descriptor.bracket_count == 0 || !descriptor.brackets.is_null());
        if descriptor.bracket_count == 0 {
            return Vec::new();
        }
        // SAFETY: descriptors point at static bracket-pair arrays.
        let values =
            unsafe { std::slice::from_raw_parts(descriptor.brackets, descriptor.bracket_count) };
        values
            .iter()
            .map(|pair| {
                (
                    pair.open.to_str().expect("open bracket UTF-8").to_owned(),
                    pair.close.to_str().expect("close bracket UTF-8").to_owned(),
                )
            })
            .collect()
    }

    pub(crate) fn language_from_descriptor(
        descriptor: &ManjaLanguageDescriptorV1,
    ) -> tree_sitter::Language {
        let get_grammar = descriptor.get_grammar.expect("get_grammar callback");
        // SAFETY: the callback returns the official static grammar pointer.
        let pointer = unsafe { get_grammar() };
        assert!(!pointer.is_null(), "grammar pointer is null");
        // SAFETY: `Language` is transparent over the grammar pointer and
        // deleting a non-WASM static grammar pointer is a no-op.
        unsafe { std::mem::transmute::<*const c_void, tree_sitter::Language>(pointer) }
    }

    pub(crate) fn assert_query_provenance(source: &QuerySource) {
        assert!(!source.text.trim().is_empty());
        assert!(source.upstream.starts_with("https://github.com/"));
        assert!(source.crate_version.contains(' '));
        assert_eq!(source.commit.len(), 40);
        assert!(!source.path.is_empty());
        assert_eq!(source.license, "MIT");
        assert!(source.license_file.starts_with("assets/licenses/"));
        assert!(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(source.license_file)
                .is_file()
        );
    }

    pub(crate) fn assert_query_field(expected: Option<QuerySource>, actual: ManjaString) {
        match expected {
            Some(source) => {
                Self::assert_query_provenance(&source);
                assert_eq!(actual.to_str(), Some(source.text));
            }
            None => assert_eq!(actual.to_str(), Some("")),
        }
    }
}

use std::ffi::c_void;
use std::mem::size_of;
use std::ptr;

use abi::{
    ManjaHostApiV1, ManjaLanguageDescriptorV1, ManjaPluginDescriptorV1, ManjaStatus, ManjaString,
    PluginAbi,
};

use crate::consts::{
    LICENSE_FILE, QUERIES, UPSTREAM_COMMIT, UPSTREAM_REPOSITORY, UPSTREAM_VERSION,
};
use crate::{LanguagePlugin, QuerySource};

struct MockHost {
    registered: Option<*const ManjaLanguageDescriptorV1>,
    register_status: i32,
}

impl MockHost {
    fn new() -> Self {
        Self {
            registered: None,
            register_status: ManjaStatus::OK,
        }
    }

    unsafe extern "C" fn register_language(
        host: *mut c_void,
        language: *const ManjaLanguageDescriptorV1,
    ) -> i32 {
        if host.is_null() || language.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        // SAFETY: callers pass a live `MockHost` pointer for this call.
        let host = unsafe { &mut *host.cast::<MockHost>() };
        host.registered = Some(language);
        host.register_status
    }

    fn api(&mut self) -> ManjaHostApiV1 {
        ManjaHostApiV1 {
            struct_size: size_of::<ManjaHostApiV1>() as u32,
            abi_major: PluginAbi::MAJOR,
            abi_minor: PluginAbi::MINOR,
            host: ptr::from_mut(self).cast(),
            log: None,
            register_language: Some(Self::register_language),
            register_syntax_service: None,
            find_language: None,
            document_length: None,
            document_read: None,
        }
    }
}

struct TestView;

impl TestView {
    fn strings(pointer: *const ManjaString, count: usize) -> Vec<String> {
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

    fn extensions(descriptor: &ManjaLanguageDescriptorV1) -> Vec<String> {
        Self::strings(descriptor.extensions, descriptor.extension_count)
    }

    fn filenames(descriptor: &ManjaLanguageDescriptorV1) -> Vec<String> {
        Self::strings(descriptor.filenames, descriptor.filename_count)
    }

    fn brackets(descriptor: &ManjaLanguageDescriptorV1) -> Vec<(String, String)> {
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

    fn language_from_descriptor(descriptor: &ManjaLanguageDescriptorV1) -> tree_sitter::Language {
        let get_grammar = descriptor.get_grammar.expect("get_grammar callback");
        // SAFETY: the callback returns the official static grammar pointer.
        let pointer = unsafe { get_grammar() };
        assert!(!pointer.is_null(), "grammar pointer is null");
        // SAFETY: `Language` is transparent over the grammar pointer and
        // deleting a non-WASM static grammar pointer is a no-op.
        unsafe { std::mem::transmute::<*const c_void, tree_sitter::Language>(pointer) }
    }

    fn assert_query_provenance(source: &QuerySource) {
        assert!(!source.text.trim().is_empty());
        assert!(source.upstream.starts_with("https://github.com/"));
        assert!(source.crate_version.contains(' '));
        assert_eq!(source.commit.len(), 40);
        assert_eq!(source.license, "MIT");
        assert!(source.license_file.starts_with("assets/licenses/"));
        assert!(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(source.license_file)
                .is_file()
        );
    }

    fn assert_query_field(expected: Option<QuerySource>, actual: ManjaString) {
        match expected {
            Some(source) => {
                Self::assert_query_provenance(&source);
                assert_eq!(actual.to_str(), Some(source.text));
            }
            None => assert_eq!(actual.to_str(), Some("")),
        }
    }
}

#[test]
fn descriptor_metadata_matches_previous_language_values() {
    let plugin = LanguagePlugin::descriptor();
    assert_eq!(plugin.plugin_id.to_str(), Some("language.bash"));
    assert_eq!(plugin.version.to_str(), Some(env!("CARGO_PKG_VERSION")));
    assert!(plugin.activate.is_some());
    assert!(plugin.deactivate.is_some());

    let language = LanguagePlugin::language();
    assert_eq!(language.id.to_str(), Some("bash"));
    assert_eq!(language.display_name.to_str(), Some("Bash"));
    assert_eq!(
        TestView::extensions(language),
        vec![
            "sh".to_owned(),
            "bash".to_owned(),
            "zsh".to_owned(),
            "ksh".to_owned()
        ]
    );
    assert_eq!(
        TestView::filenames(language),
        vec![
            ".bashrc".to_owned(),
            ".bash_profile".to_owned(),
            ".bash_logout".to_owned(),
            ".profile".to_owned(),
            ".zshrc".to_owned(),
            ".zshenv".to_owned()
        ]
    );
    assert_eq!(language.line_comment.to_str(), Some("#"));
    let (block_start, block_end) = ("", "");
    assert_eq!(language.block_comment_start.to_str(), Some(block_start));
    assert_eq!(language.block_comment_end.to_str(), Some(block_end));
    let expected_pairs: &[(&str, &str)] = &[("(", ")"), ("[", "]"), ("{", "}")];
    let expected_brackets: Vec<(String, String)> = expected_pairs
        .iter()
        .map(|(open, close)| ((*open).to_owned(), (*close).to_owned()))
        .collect();
    assert_eq!(TestView::brackets(language), expected_brackets);

    assert_eq!(
        UPSTREAM_REPOSITORY,
        "https://github.com/tree-sitter/tree-sitter-bash"
    );
    assert_eq!(UPSTREAM_VERSION, "tree-sitter-bash 0.25.1");
    assert_eq!(UPSTREAM_COMMIT, "a06c2e4415e9bc0346c6b86d401879ffb44058f7");
    assert_eq!(LICENSE_FILE, "assets/licenses/bash.LICENSE");

    TestView::assert_query_field(QUERIES.highlights, language.highlights_query);
    TestView::assert_query_field(QUERIES.injections, language.injections_query);
    TestView::assert_query_field(QUERIES.locals, language.locals_query);
    TestView::assert_query_field(QUERIES.tags, language.tags_query);
    assert!(
        !language
            .highlights_query
            .to_str()
            .expect("highlights UTF-8")
            .trim()
            .is_empty()
    );
    assert_eq!(language.grammar_abi_version, PluginAbi::GRAMMAR_ABI_VERSION);
}

#[test]
fn descriptor_abi_layout_and_version_match() {
    assert_eq!(PluginAbi::MAJOR, 1);
    assert_eq!(PluginAbi::MINOR, 0);
    assert_eq!(PluginAbi::GRAMMAR_ABI_VERSION, 15);
    assert!(PluginAbi::HEADER.contains("MANJA_GRAMMAR_ABI_VERSION 15u"));
    assert_eq!(size_of::<ManjaString>(), 2 * size_of::<usize>());
    if size_of::<usize>() == 8 {
        assert_eq!(size_of::<ManjaLanguageDescriptorV1>(), 224);
        assert_eq!(size_of::<ManjaPluginDescriptorV1>(), 64);
    }

    let plugin = LanguagePlugin::descriptor();
    assert_eq!(
        plugin.struct_size as usize,
        size_of::<ManjaPluginDescriptorV1>()
    );
    assert_eq!(plugin.abi_major, PluginAbi::MAJOR);
    assert_eq!(plugin.abi_minor, PluginAbi::MINOR);

    let language = LanguagePlugin::language();
    assert_eq!(
        language.struct_size as usize,
        size_of::<ManjaLanguageDescriptorV1>()
    );
    assert_eq!(language.abi_major, PluginAbi::MAJOR);
    assert_eq!(language.abi_minor, PluginAbi::MINOR);
    assert_eq!(language.grammar_abi_version, 15);
}

#[test]
fn static_pointers_are_stable_and_activation_registers_language() {
    let descriptor = LanguagePlugin::descriptor();
    let language = LanguagePlugin::language();
    assert!(ptr::eq(descriptor, LanguagePlugin::descriptor()));
    assert!(ptr::eq(language, LanguagePlugin::language()));
    // SAFETY: exported ABI entry takes no arguments and returns a static pointer.
    let exported = unsafe { crate::manja_plugin_descriptor_v1() };
    assert!(ptr::eq(exported, descriptor));

    let activate = descriptor.activate.expect("activate callback");
    let deactivate = descriptor.deactivate.expect("deactivate callback");
    // SAFETY: null host pointer is explicitly accepted by the callback contract.
    assert_eq!(
        unsafe { activate(ptr::null()) },
        ManjaStatus::INVALID_ARGUMENT
    );

    let mut mock = MockHost::new();
    let mut host = mock.api();
    host.abi_major = PluginAbi::MAJOR + 1;
    // SAFETY: `host` is a valid readable host API table for this call.
    assert_eq!(unsafe { activate(&host) }, ManjaStatus::ABI_MISMATCH);
    host.abi_major = PluginAbi::MAJOR;
    host.struct_size = 0;
    // SAFETY: `host` is a valid readable host API table for this call.
    assert_eq!(unsafe { activate(&host) }, ManjaStatus::ABI_MISMATCH);
    let mut no_register = mock.api();
    no_register.register_language = None;
    // SAFETY: `no_register` has the full V1 layout and a null callback.
    assert_eq!(unsafe { activate(&no_register) }, ManjaStatus::UNSUPPORTED);

    let valid = mock.api();
    // SAFETY: `valid` points at the live `mock` handler for this call.
    assert_eq!(unsafe { activate(&valid) }, ManjaStatus::OK);
    assert!(mock.registered.is_some_and(|p| ptr::eq(p, language)));
    let first = mock.registered;
    // SAFETY: `valid` still points at the live `mock` handler for this call.
    assert_eq!(unsafe { activate(&valid) }, ManjaStatus::OK);
    assert_eq!(mock.registered, first);
    assert!(mock.registered.is_some_and(|p| ptr::eq(p, language)));

    mock.register_status = ManjaStatus::ALREADY_EXISTS;
    let failing = mock.api();
    // SAFETY: `failing` points at the live `mock` handler for this call.
    assert_eq!(unsafe { activate(&failing) }, ManjaStatus::ALREADY_EXISTS);
    // SAFETY: deactivate takes no arguments and owns no state to release.
    assert_eq!(unsafe { deactivate() }, ManjaStatus::OK);
}

#[test]
fn grammar_and_queries_are_available_and_compile() {
    assert_eq!(PluginAbi::GRAMMAR_ABI_VERSION, 15);
    assert_eq!(tree_sitter::LANGUAGE_VERSION, 15);
    let minimum_grammar_abi = tree_sitter::MIN_COMPATIBLE_LANGUAGE_VERSION;
    let descriptor = LanguagePlugin::language();
    let get_grammar = descriptor.get_grammar.expect("get_grammar callback");
    // SAFETY: callback returns the static official grammar pointer.
    let raw = unsafe { get_grammar() };
    // SAFETY: callback returns the static official grammar pointer.
    let raw_again = unsafe { get_grammar() };
    assert!(!raw.is_null());
    assert_eq!(raw, raw_again);

    let language = TestView::language_from_descriptor(descriptor);
    let grammar_abi = language.abi_version();
    assert!(
        (minimum_grammar_abi..=PluginAbi::GRAMMAR_ABI_VERSION as usize).contains(&grammar_abi),
        "grammar ABI {grammar_abi} is outside tree-sitter compatible range"
    );
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&language)
        .expect("pinned grammar is accepted by tree-sitter");

    for (kind, source) in [
        (
            "highlights",
            descriptor
                .highlights_query
                .to_str()
                .expect("highlights UTF-8"),
        ),
        (
            "injections",
            descriptor
                .injections_query
                .to_str()
                .expect("injections UTF-8"),
        ),
        (
            "locals",
            descriptor.locals_query.to_str().expect("locals UTF-8"),
        ),
        ("tags", descriptor.tags_query.to_str().expect("tags UTF-8")),
    ] {
        if !source.is_empty() {
            let query = tree_sitter::Query::new(&language, source);
            assert!(
                query.is_ok(),
                "{kind} query failed to compile: {:?}",
                query.err()
            );
        }
    }
}

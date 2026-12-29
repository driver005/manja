use std::collections::HashSet;
use std::ffi::c_void;
use std::mem::size_of;
use std::ptr;

use languages::{BuiltinLanguagePlugins, BuiltinLanguageRegistry, QuerySource};
use tree_sitter::Language;
use wrapper::{
    ManjaBracketPairV1, ManjaHostApiV1, ManjaLanguageDescriptorV1, ManjaPluginDescriptorV1,
    ManjaStatus, ManjaString, PluginAbi,
};

struct MockHost {
    registered: Vec<*const ManjaLanguageDescriptorV1>,
}

unsafe extern "C" fn mock_register_language(
    host: *mut c_void,
    language: *const ManjaLanguageDescriptorV1,
) -> i32 {
    if host.is_null() || language.is_null() {
        return ManjaStatus::INVALID_ARGUMENT;
    }
    // SAFETY: the test sets `host` to a live `MockHost` for the duration of
    // each activation call.
    let host = unsafe { &mut *host.cast::<MockHost>() };
    host.registered.push(language);
    ManjaStatus::OK
}

fn mock_host_api(host: &mut MockHost) -> ManjaHostApiV1 {
    ManjaHostApiV1 {
        struct_size: size_of::<ManjaHostApiV1>() as u32,
        abi_major: PluginAbi::MAJOR,
        abi_minor: PluginAbi::MINOR,
        host: ptr::from_mut(host).cast(),
        log: None,
        register_language: Some(mock_register_language),
        register_syntax_service: None,
        find_language: None,
        document_length: None,
        document_read: None,
    }
}

fn strings(pointer: *const ManjaString, count: usize) -> Vec<String> {
    assert!(count == 0 || !pointer.is_null());
    if count == 0 {
        return Vec::new();
    }
    // SAFETY: built-in descriptors point at static arrays of `count`
    // `ManjaString` values.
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
    strings(descriptor.extensions, descriptor.extension_count)
}

fn filenames(descriptor: &ManjaLanguageDescriptorV1) -> Vec<String> {
    strings(descriptor.filenames, descriptor.filename_count)
}

fn brackets(descriptor: &ManjaLanguageDescriptorV1) -> Vec<(String, String)> {
    assert!(descriptor.bracket_count == 0 || !descriptor.brackets.is_null());
    if descriptor.bracket_count == 0 {
        return Vec::new();
    }
    // SAFETY: built-in descriptors point at static bracket-pair arrays.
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

fn language_from_descriptor(descriptor: &ManjaLanguageDescriptorV1) -> Language {
    let get_grammar = descriptor.get_grammar.expect("get_grammar callback");
    // SAFETY: the callback returns the official static grammar pointer.
    let pointer = unsafe { get_grammar() };
    assert!(!pointer.is_null(), "grammar pointer is null");
    // SAFETY: `Language` is `#[repr(transparent)]` over the grammar pointer and
    // deleting a non-WASM static grammar pointer is a no-op.
    unsafe { std::mem::transmute::<*const c_void, Language>(pointer) }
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
            assert_query_provenance(&source);
            assert_eq!(actual.to_str(), Some(source.text));
        }
        None => assert_eq!(actual.to_str(), Some("")),
    }
}

#[test]
fn activation_registers_each_language_once() {
    let plugins = BuiltinLanguagePlugins::descriptors();
    let languages = BuiltinLanguagePlugins::languages();
    assert_eq!(plugins.len(), 13);
    assert_eq!(plugins.len(), languages.len());

    let mut mock = Box::new(MockHost {
        registered: Vec::new(),
    });
    let host = mock_host_api(&mut mock);

    for plugin in plugins {
        let plugin_id = plugin.plugin_id.to_str().expect("plugin id UTF-8");
        let expected_language_id = plugin_id
            .strip_prefix("language.")
            .unwrap_or_else(|| panic!("bad plugin id {plugin_id}"));
        let before = mock.registered.len();
        let activate = plugin.activate.expect("activate callback");
        // SAFETY: `host` is a valid `ManjaHostApiV1` for this call.
        assert_eq!(unsafe { activate(&host) }, ManjaStatus::OK);
        assert_eq!(mock.registered.len(), before + 1);
        // SAFETY: the mock just pushed the pointer supplied by the callback,
        // which points at a static language descriptor.
        let language = unsafe { &*mock.registered[before] };
        assert_eq!(language.id.to_str(), Some(expected_language_id));
        assert!(std::ptr::eq(
            language,
            BuiltinLanguagePlugins::find_language(expected_language_id).expect("static descriptor")
        ));
        let deactivate = plugin.deactivate.expect("deactivate callback");
        // SAFETY: deactivate takes no arguments and touches no state.
        assert_eq!(unsafe { deactivate() }, ManjaStatus::OK);
    }
    assert_eq!(mock.registered.len(), plugins.len());
}

#[test]
fn descriptor_ids_strings_and_metadata_are_valid() {
    let mut plugin_ids = HashSet::new();
    let mut language_ids = HashSet::new();
    let mut extensions_seen = HashSet::new();
    let mut filenames_seen = HashSet::new();

    for plugin in BuiltinLanguagePlugins::descriptors() {
        let plugin_id = plugin.plugin_id.to_str().expect("plugin id is valid UTF-8");
        assert!(plugin_id.starts_with("language."));
        assert!(plugin_ids.insert(plugin_id.to_owned()));
        let version = plugin.version.to_str().expect("version is valid UTF-8");
        assert!(!version.is_empty());
        assert!(plugin.activate.is_some());
        assert!(plugin.deactivate.is_some());
    }

    assert_eq!(
        BuiltinLanguagePlugins::user_languages().len() + 1,
        BuiltinLanguagePlugins::languages().len()
    );
    assert_eq!(
        BuiltinLanguagePlugins::hidden_language_ids(),
        &["markdown_inline"]
    );

    for descriptor in BuiltinLanguagePlugins::languages() {
        let id = descriptor.id.to_str().expect("language id UTF-8");
        let name = descriptor
            .display_name
            .to_str()
            .expect("language name UTF-8");
        assert!(language_ids.insert(id.to_owned()), "duplicate id {id}");
        assert!(!id.is_empty());
        assert_eq!(id, id.to_ascii_lowercase());
        assert!(!name.is_empty());
        assert_eq!(descriptor.id.to_str(), Some(id));
        assert_eq!(descriptor.id.len, id.len());
        assert_eq!(descriptor.display_name.len, name.len());
        assert!(descriptor.line_comment.to_str().is_some());
        assert!(descriptor.block_comment_start.to_str().is_some());
        assert!(descriptor.block_comment_end.to_str().is_some());

        let queries = BuiltinLanguagePlugins::query_sources(id).expect("query sources");
        assert_query_field(queries.highlights, descriptor.highlights_query);
        assert_query_field(queries.injections, descriptor.injections_query);
        assert_query_field(queries.locals, descriptor.locals_query);
        assert_query_field(queries.tags, descriptor.tags_query);
        assert!(
            !descriptor
                .highlights_query
                .to_str()
                .expect("highlights UTF-8")
                .trim()
                .is_empty(),
            "{id} has no highlight query"
        );

        let hidden = BuiltinLanguagePlugins::is_hidden(id);
        assert_eq!(hidden, id == "markdown_inline");
        let language_extensions = extensions(descriptor);
        let language_filenames = filenames(descriptor);
        if hidden {
            assert!(language_extensions.is_empty());
            assert!(language_filenames.is_empty());
        } else {
            assert!(!language_extensions.is_empty() || !language_filenames.is_empty());
        }
        for extension in &language_extensions {
            assert!(!extension.starts_with('.'));
            assert_eq!(extension, &extension.to_ascii_lowercase());
            if !hidden {
                assert!(
                    extensions_seen.insert(extension.clone()),
                    "duplicate extension {extension}"
                );
            }
        }
        for filename in &language_filenames {
            assert!(!filename.is_empty());
            assert!(
                filenames_seen.insert(filename.to_ascii_lowercase()),
                "duplicate filename {filename}"
            );
        }
        for (open, close) in brackets(descriptor) {
            assert!(!open.is_empty());
            assert!(!close.is_empty());
        }
    }
}

#[test]
fn every_grammar_and_query_compiles() {
    assert_eq!(PluginAbi::GRAMMAR_ABI_VERSION, 15);
    assert_eq!(tree_sitter::LANGUAGE_VERSION, 15);
    let minimum_grammar_abi = tree_sitter::MIN_COMPATIBLE_LANGUAGE_VERSION;

    for descriptor in BuiltinLanguagePlugins::languages() {
        let id = descriptor.id.to_str().expect("language id UTF-8");
        assert_eq!(
            descriptor.grammar_abi_version,
            PluginAbi::GRAMMAR_ABI_VERSION
        );
        let language = language_from_descriptor(descriptor);
        let grammar_abi = language.abi_version();
        assert!(
            (minimum_grammar_abi..=PluginAbi::GRAMMAR_ABI_VERSION as usize).contains(&grammar_abi),
            "{id} grammar ABI {grammar_abi} is outside tree-sitter compatible range"
        );
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&language)
            .unwrap_or_else(|error| panic!("{id} grammar rejected: {error:?}"));

        let highlights = descriptor
            .highlights_query
            .to_str()
            .expect("highlights query UTF-8");
        let injections = descriptor
            .injections_query
            .to_str()
            .expect("injections query UTF-8");
        let locals = descriptor
            .locals_query
            .to_str()
            .expect("locals query UTF-8");
        let tags = descriptor.tags_query.to_str().expect("tags query UTF-8");

        for (kind, source) in [
            ("highlights", highlights),
            ("injections", injections),
            ("locals", locals),
            ("tags", tags),
        ] {
            if !source.is_empty() {
                let query = tree_sitter::Query::new(&language, source);
                assert!(
                    query.is_ok(),
                    "{id} {kind} query failed to compile: {:?}",
                    query.err()
                );
            }
        }

        let config = tree_sitter_highlight::HighlightConfiguration::new(
            language, id, highlights, injections, locals,
        );
        assert!(
            config.is_ok(),
            "{id} highlight configuration failed: {:?}",
            config.err()
        );
    }
}

struct ExpectedLanguage {
    id: &'static str,
    name: &'static str,
    extensions: &'static [&'static str],
    filenames: &'static [&'static str],
    line_comment: Option<&'static str>,
    block_comment: Option<(&'static str, &'static str)>,
    brackets: &'static [(&'static str, &'static str)],
}

const EXPECTED_LANGUAGES: &[ExpectedLanguage] = &[
    ExpectedLanguage {
        id: "rust",
        name: "Rust",
        extensions: &["rs"],
        filenames: &[],
        line_comment: Some("//"),
        block_comment: Some(("/*", "*/")),
        brackets: &[("(", ")"), ("[", "]"), ("{", "}")],
    },
    ExpectedLanguage {
        id: "json",
        name: "JSON",
        extensions: &["json", "jsonc"],
        filenames: &[],
        line_comment: None,
        block_comment: None,
        brackets: &[("{", "}"), ("[", "]")],
    },
    ExpectedLanguage {
        id: "markdown",
        name: "Markdown",
        extensions: &["md", "markdown", "mdown", "mkd"],
        filenames: &[],
        line_comment: None,
        block_comment: Some(("<!--", "-->")),
        brackets: &[("[", "]"), ("(", ")")],
    },
    ExpectedLanguage {
        id: "markdown_inline",
        name: "Markdown Inline",
        extensions: &[],
        filenames: &[],
        line_comment: None,
        block_comment: None,
        brackets: &[("[", "]"), ("(", ")")],
    },
    ExpectedLanguage {
        id: "toml",
        name: "TOML",
        extensions: &["toml"],
        filenames: &["Cargo.toml", "Cargo.lock", "pyproject.toml"],
        line_comment: Some("#"),
        block_comment: None,
        brackets: &[("{", "}"), ("[", "]")],
    },
    ExpectedLanguage {
        id: "typescript",
        name: "TypeScript",
        extensions: &["ts", "mts", "cts"],
        filenames: &[],
        line_comment: Some("//"),
        block_comment: Some(("/*", "*/")),
        brackets: &[("(", ")"), ("[", "]"), ("{", "}")],
    },
    ExpectedLanguage {
        id: "tsx",
        name: "TSX",
        extensions: &["tsx"],
        filenames: &[],
        line_comment: Some("//"),
        block_comment: Some(("/*", "*/")),
        brackets: &[("(", ")"), ("[", "]"), ("{", "}")],
    },
    ExpectedLanguage {
        id: "python",
        name: "Python",
        extensions: &["py", "pyi", "pyw"],
        filenames: &[],
        line_comment: Some("#"),
        block_comment: None,
        brackets: &[("(", ")"), ("[", "]"), ("{", "}")],
    },
    ExpectedLanguage {
        id: "yaml",
        name: "YAML",
        extensions: &["yaml", "yml"],
        filenames: &[],
        line_comment: Some("#"),
        block_comment: None,
        brackets: &[("{", "}"), ("[", "]")],
    },
    ExpectedLanguage {
        id: "bash",
        name: "Bash",
        extensions: &["sh", "bash", "zsh", "ksh"],
        filenames: &[
            ".bashrc",
            ".bash_profile",
            ".bash_logout",
            ".profile",
            ".zshrc",
            ".zshenv",
        ],
        line_comment: Some("#"),
        block_comment: None,
        brackets: &[("(", ")"), ("[", "]"), ("{", "}")],
    },
    ExpectedLanguage {
        id: "javascript",
        name: "JavaScript",
        extensions: &["js", "mjs", "cjs", "jsx"],
        filenames: &[],
        line_comment: Some("//"),
        block_comment: Some(("/*", "*/")),
        brackets: &[("(", ")"), ("[", "]"), ("{", "}")],
    },
    ExpectedLanguage {
        id: "css",
        name: "CSS",
        extensions: &["css"],
        filenames: &[],
        line_comment: None,
        block_comment: Some(("/*", "*/")),
        brackets: &[("(", ")"), ("[", "]"), ("{", "}")],
    },
    ExpectedLanguage {
        id: "html",
        name: "HTML",
        extensions: &["html", "htm", "xhtml"],
        filenames: &[],
        line_comment: None,
        block_comment: Some(("<!--", "-->")),
        brackets: &[],
    },
];

#[test]
fn registry_lookup_detection_and_previous_data_are_preserved() {
    let registry = BuiltinLanguageRegistry::new();
    assert_eq!(registry.languages().len(), EXPECTED_LANGUAGES.len());
    assert_eq!(
        BuiltinLanguagePlugins::languages().len(),
        EXPECTED_LANGUAGES.len()
    );

    for expected in EXPECTED_LANGUAGES {
        let descriptor = registry
            .get(expected.id)
            .unwrap_or_else(|| panic!("missing {}", expected.id));
        assert_eq!(descriptor.id.to_str(), Some(expected.id));
        assert_eq!(descriptor.display_name.to_str(), Some(expected.name));
        assert_eq!(extensions(descriptor), expected.extensions);
        assert_eq!(filenames(descriptor), expected.filenames);
        assert_eq!(
            descriptor.line_comment.to_str(),
            Some(expected.line_comment.unwrap_or(""))
        );
        let (start, end) = expected.block_comment.unwrap_or(("", ""));
        assert_eq!(descriptor.block_comment_start.to_str(), Some(start));
        assert_eq!(descriptor.block_comment_end.to_str(), Some(end));
        let actual_brackets = brackets(descriptor);
        let expected_brackets: Vec<(String, String)> = expected
            .brackets
            .iter()
            .map(|(open, close)| ((*open).to_owned(), (*close).to_owned()))
            .collect();
        assert_eq!(actual_brackets, expected_brackets);
    }

    let rust = registry.get("rust").expect("rust definition");
    assert_eq!(rust.display_name.to_str(), Some("Rust"));
    assert_eq!(rust.line_comment.to_str(), Some("//"));
    assert_eq!(rust.block_comment_start.to_str(), Some("/*"));
    assert_eq!(rust.block_comment_end.to_str(), Some("*/"));

    assert_eq!(
        registry.get("RUST").and_then(|d| d.id.to_str()),
        Some("rust")
    );
    assert_eq!(
        registry.find_by_extension("rs").and_then(|d| d.id.to_str()),
        Some("rust")
    );
    assert_eq!(
        registry
            .find_by_extension(".RS")
            .and_then(|d| d.id.to_str()),
        Some("rust")
    );
    assert_eq!(
        registry
            .find_by_extension("tsx")
            .and_then(|d| d.id.to_str()),
        Some("tsx")
    );
    assert_eq!(
        registry
            .find_by_filename("Cargo.toml")
            .and_then(|d| d.id.to_str()),
        Some("toml")
    );
    assert_eq!(
        registry
            .find_by_filename(".bashrc")
            .and_then(|d| d.id.to_str()),
        Some("bash")
    );
    assert_eq!(
        registry
            .detect_path("/tmp/project/src/main.rs")
            .and_then(|d| d.id.to_str()),
        Some("rust")
    );
    assert_eq!(
        registry
            .detect_path("/tmp/project/Cargo.toml")
            .and_then(|d| d.id.to_str()),
        Some("toml")
    );
    assert_eq!(
        registry
            .detect_path("/tmp/project/App.tsx")
            .and_then(|d| d.id.to_str()),
        Some("tsx")
    );
    assert_eq!(
        BuiltinLanguagePlugins::detect_path("/tmp/project/App.tsx").and_then(|d| d.id.to_str()),
        Some("tsx")
    );
    assert_eq!(
        BuiltinLanguagePlugins::find_language("markdown_inline").and_then(|d| d.id.to_str()),
        Some("markdown_inline")
    );
    assert!(BuiltinLanguagePlugins::is_hidden("markdown_inline"));
    assert_eq!(
        BuiltinLanguagePlugins::find_plugin("language.rust").and_then(|p| p.plugin_id.to_str()),
        Some("language.rust")
    );
    assert_eq!(
        BuiltinLanguagePlugins::find_plugin("language.markdown_inline")
            .and_then(|p| p.plugin_id.to_str()),
        Some("language.markdown_inline")
    );
    assert!(registry.find_by_extension("md_inline").is_none());
    assert!(
        BuiltinLanguagePlugins::user_languages()
            .iter()
            .all(|language| language.id.to_str() != Some("markdown_inline"))
    );

    assert!(registry.get("not-a-language").is_none());
    assert!(registry.find_by_extension("unknownext").is_none());
    assert!(registry.find_by_filename("Makefile.unknown").is_none());
    assert!(registry.detect_path("file.unknownext").is_none());
    assert!(registry.detect_path("no_extension").is_none());
    assert!(BuiltinLanguagePlugins::detect_path("file.unknownext").is_none());
    assert!(BuiltinLanguagePlugins::query_sources("not-a-language").is_none());

    assert!(BuiltinLanguagePlugins::matches_path("markdown", "notes.md"));
    assert!(BuiltinLanguagePlugins::matches_path(
        "markdown",
        "README.MARKDOWN"
    ));
    assert!(!BuiltinLanguagePlugins::matches_path(
        "markdown", "notes.rs"
    ));
    assert!(!BuiltinLanguagePlugins::matches_path("missing", "notes.md"));
}

#[test]
fn c_abi_descriptor_layout_matches_wrapper() {
    assert_eq!(PluginAbi::MAJOR, 1);
    assert_eq!(PluginAbi::MINOR, 0);
    assert_eq!(PluginAbi::GRAMMAR_ABI_VERSION, 15);
    assert!(PluginAbi::HEADER.contains("MANJA_GRAMMAR_ABI_VERSION 15u"));

    assert_eq!(size_of::<ManjaString>(), 2 * size_of::<usize>());
    assert_eq!(
        size_of::<ManjaBracketPairV1>(),
        2 * size_of::<ManjaString>()
    );
    if size_of::<usize>() == 8 {
        assert_eq!(size_of::<ManjaLanguageDescriptorV1>(), 224);
        assert_eq!(size_of::<ManjaPluginDescriptorV1>(), 64);
    }

    for plugin in BuiltinLanguagePlugins::descriptors() {
        assert_eq!(
            plugin.struct_size as usize,
            size_of::<ManjaPluginDescriptorV1>()
        );
        assert_eq!(plugin.abi_major, PluginAbi::MAJOR);
        assert_eq!(plugin.abi_minor, PluginAbi::MINOR);
    }
    for language in BuiltinLanguagePlugins::languages() {
        assert_eq!(
            language.struct_size as usize,
            size_of::<ManjaLanguageDescriptorV1>()
        );
        assert_eq!(language.abi_major, PluginAbi::MAJOR);
        assert_eq!(language.abi_minor, PluginAbi::MINOR);
        assert_eq!(language.grammar_abi_version, 15);
    }
}

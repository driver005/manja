use std::collections::HashSet;

use manja_languages::{
    BUILTIN_DEFINITIONS, LanguageDefinition, QuerySource, builtin_registry, detect_language,
    find_definition,
};
use tree_sitter::Language;

fn grammar(key: &str) -> Language {
    match key {
        "rust" => tree_sitter_rust::LANGUAGE.into(),
        "json" => tree_sitter_json::LANGUAGE.into(),
        "markdown" => tree_sitter_md::LANGUAGE.into(),
        "markdown_inline" => tree_sitter_md::INLINE_LANGUAGE.into(),
        "toml" => tree_sitter_toml_ng::LANGUAGE.into(),
        "typescript" => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
        "tsx" => tree_sitter_typescript::LANGUAGE_TSX.into(),
        "python" => tree_sitter_python::LANGUAGE.into(),
        "yaml" => tree_sitter_yaml::LANGUAGE.into(),
        "bash" => tree_sitter_bash::LANGUAGE.into(),
        "javascript" => tree_sitter_javascript::LANGUAGE.into(),
        "css" => tree_sitter_css::LANGUAGE.into(),
        "html" => tree_sitter_html::LANGUAGE.into(),
        other => panic!("test lacks a grammar mapping for {other}"),
    }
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

#[test]
fn builtin_definitions_are_unique_and_complete() {
    let mut ids = HashSet::new();
    let mut extensions = HashSet::new();
    let mut filenames = HashSet::new();
    for definition in BUILTIN_DEFINITIONS {
        assert!(ids.insert(definition.id), "duplicate id {}", definition.id);
        assert!(!definition.name.is_empty());
        assert!(!definition.grammar.is_empty());
        for extension in definition.extensions {
            assert!(!extension.starts_with('.'));
            assert_eq!(*extension, extension.to_ascii_lowercase());
            if !definition.hidden {
                assert!(
                    extensions.insert(*extension),
                    "duplicate extension {extension}"
                );
            }
        }
        for filename in definition.filenames {
            assert!(filenames.insert(filename.to_ascii_lowercase()));
        }
        if !definition.hidden {
            assert!(
                !definition.extensions.is_empty() || !definition.filenames.is_empty(),
                "{} has no file associations",
                definition.id
            );
        }
        assert!(
            definition.queries.highlights.is_some(),
            "{} has no highlight query",
            definition.id
        );
    }
}

#[test]
fn every_query_compiles_for_every_builtin_language() {
    for definition in BUILTIN_DEFINITIONS {
        let language = grammar(definition.grammar);
        let queries = &definition.queries;
        let highlights = queries
            .highlights
            .as_ref()
            .map(|source| source.text)
            .unwrap_or("");
        let injections = queries
            .injections
            .as_ref()
            .map(|source| source.text)
            .unwrap_or("");
        let locals = queries
            .locals
            .as_ref()
            .map(|source| source.text)
            .unwrap_or("");

        for source in [
            queries.highlights.as_ref(),
            queries.injections.as_ref(),
            queries.locals.as_ref(),
            queries.tags.as_ref(),
        ]
        .into_iter()
        .flatten()
        {
            assert_query_provenance(source);
        }

        let config = tree_sitter_highlight::HighlightConfiguration::new(
            language,
            definition.id,
            highlights,
            injections,
            locals,
        );
        assert!(
            config.is_ok(),
            "{} queries failed to compile: {:?}",
            definition.id,
            config.err()
        );
    }
}

#[test]
fn registry_lookup_and_detection() {
    let registry = builtin_registry();
    assert!(registry.definitions().len() >= 12);

    let rust = registry.get("rust").expect("rust definition");
    assert_eq!(rust.name, "Rust");
    assert_eq!(rust.line_comment, Some("//"));
    assert_eq!(rust.block_comment, Some(("/*", "*/")));

    assert_eq!(registry.get("RUST").map(|d| d.id), Some("rust"));
    assert_eq!(registry.find_by_extension("rs").map(|d| d.id), Some("rust"));
    assert_eq!(
        registry.find_by_extension(".RS").map(|d| d.id),
        Some("rust")
    );
    assert_eq!(registry.find_by_extension("tsx").map(|d| d.id), Some("tsx"));
    assert_eq!(
        registry.find_by_filename("Cargo.toml").map(|d| d.id),
        Some("toml")
    );
    assert_eq!(
        registry.find_by_filename(".bashrc").map(|d| d.id),
        Some("bash")
    );
    assert_eq!(
        registry
            .detect_path("/tmp/project/src/main.rs")
            .map(|d| d.id),
        Some("rust")
    );
    assert_eq!(
        registry
            .detect_path("/tmp/project/Cargo.toml")
            .map(|d| d.id),
        Some("toml")
    );
    assert_eq!(
        registry.detect_path("/tmp/project/App.tsx").map(|d| d.id),
        Some("tsx")
    );
    assert_eq!(
        find_definition("markdown_inline").map(|d| d.id),
        Some("markdown_inline")
    );
    assert!(find_definition("markdown_inline").is_some_and(|d| d.hidden));
    assert!(registry.find_by_extension("md_inline").is_none());
}

#[test]
fn unknown_languages_and_extensions_return_none() {
    let registry = builtin_registry();
    assert!(registry.get("not-a-language").is_none());
    assert!(registry.find_by_extension("unknownext").is_none());
    assert!(registry.find_by_filename("Makefile.unknown").is_none());
    assert!(detect_language("file.unknownext").is_none());
    assert!(detect_language("no_extension").is_none());
}

#[test]
fn language_definition_matches_path() {
    let markdown = find_definition("markdown").expect("markdown");
    assert!(markdown.matches_path("notes.md"));
    assert!(markdown.matches_path("README.MARKDOWN"));
    assert!(!markdown.matches_path("notes.rs"));

    let definition = LanguageDefinition {
        id: "test",
        name: "Test",
        grammar: "test",
        extensions: &["tst"],
        filenames: &["Testfile"],
        line_comment: Some("//"),
        block_comment: None,
        brackets: &[],
        queries: manja_languages::QuerySet::EMPTY,
        hidden: false,
    };
    assert!(definition.matches_path("dir/Testfile"));
    assert!(!definition.matches_path("dir/other.tst.bak"));
}

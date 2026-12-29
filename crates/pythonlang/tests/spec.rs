use std::ffi::c_void;
use std::mem::size_of;

use abi::{ManjaBracketPairV1, ManjaLanguageDescriptorV1, ManjaString, PluginAbi};

use crate::source::QuerySource;
use crate::spec::LanguageSpec;
use crate::types::QuerySet;

struct SpecGrammar;

impl SpecGrammar {
    unsafe extern "C" fn grammar() -> *const c_void {
        std::ptr::null()
    }
}

struct SpecView;

impl SpecView {
    fn source(text: &'static str, path: &'static str) -> QuerySource {
        QuerySource::mit(
            text,
            "https://example.invalid/upstream",
            "crate 1.0.0",
            "0123456789012345678901234567890123456789",
            path,
            "assets/licenses/test.LICENSE",
        )
    }
}

const EXTENSIONS: &[ManjaString] = &[ManjaString::from_bytes(b"demo")];
const FILENAMES: &[ManjaString] = &[ManjaString::from_bytes(b"DemoFile")];
const BRACKETS: &[ManjaBracketPairV1] = &[ManjaBracketPairV1 {
    open: ManjaString::from_bytes(b"("),
    close: ManjaString::from_bytes(b")"),
}];
const EMPTY_EXTENSIONS: &[ManjaString] = &[];
const EMPTY_FILENAMES: &[ManjaString] = &[];
const EMPTY_BRACKETS: &[ManjaBracketPairV1] = &[];

#[test]
fn into_descriptor_maps_identity_metadata_and_queries() {
    let highlights = SpecView::source("(highlights)", "queries/highlights.scm");
    let injections = SpecView::source("(injections)", "queries/injections.scm");
    let locals = SpecView::source("(locals)", "queries/locals.scm");
    let tags = SpecView::source("(tags)", "queries/tags.scm");
    let spec = LanguageSpec {
        id: "demo",
        display_name: "Demo",
        extensions: EXTENSIONS,
        filenames: FILENAMES,
        line_comment: Some("//"),
        block_comment: Some(("/*", "*/")),
        brackets: BRACKETS,
        queries: QuerySet {
            highlights: Some(highlights),
            injections: Some(injections),
            locals: Some(locals),
            tags: Some(tags),
        },
        get_grammar: SpecGrammar::grammar,
    };
    let descriptor = spec.into_descriptor();
    assert_eq!(
        descriptor.struct_size as usize,
        size_of::<ManjaLanguageDescriptorV1>()
    );
    assert_eq!(descriptor.abi_major, PluginAbi::MAJOR);
    assert_eq!(descriptor.abi_minor, PluginAbi::MINOR);
    assert_eq!(descriptor.id.to_str(), Some("demo"));
    assert_eq!(descriptor.display_name.to_str(), Some("Demo"));
    assert_eq!(descriptor.extensions, EXTENSIONS.as_ptr());
    assert_eq!(descriptor.extension_count, EXTENSIONS.len());
    assert_eq!(descriptor.filenames, FILENAMES.as_ptr());
    assert_eq!(descriptor.filename_count, FILENAMES.len());
    assert_eq!(descriptor.line_comment.to_str(), Some("//"));
    assert_eq!(descriptor.block_comment_start.to_str(), Some("/*"));
    assert_eq!(descriptor.block_comment_end.to_str(), Some("*/"));
    assert_eq!(descriptor.brackets, BRACKETS.as_ptr());
    assert_eq!(descriptor.bracket_count, BRACKETS.len());
    assert_eq!(descriptor.highlights_query.to_str(), Some("(highlights)"));
    assert_eq!(descriptor.injections_query.to_str(), Some("(injections)"));
    assert_eq!(descriptor.locals_query.to_str(), Some("(locals)"));
    assert_eq!(descriptor.tags_query.to_str(), Some("(tags)"));
    assert_eq!(
        descriptor.grammar_abi_version,
        PluginAbi::GRAMMAR_ABI_VERSION
    );
    let get_grammar = descriptor.get_grammar.expect("get_grammar callback");
    let expected_grammar: unsafe extern "C" fn() -> *const c_void = SpecGrammar::grammar;
    assert!(std::ptr::fn_addr_eq(get_grammar, expected_grammar));
}

#[test]
fn into_descriptor_uses_empty_markers_for_absent_metadata() {
    let spec = LanguageSpec {
        id: "minimal",
        display_name: "Minimal",
        extensions: EMPTY_EXTENSIONS,
        filenames: EMPTY_FILENAMES,
        line_comment: None,
        block_comment: None,
        brackets: EMPTY_BRACKETS,
        queries: QuerySet {
            highlights: None,
            injections: None,
            locals: None,
            tags: None,
        },
        get_grammar: SpecGrammar::grammar,
    };
    let descriptor = spec.into_descriptor();
    assert!(descriptor.extensions.is_null());
    assert_eq!(descriptor.extension_count, 0);
    assert!(descriptor.filenames.is_null());
    assert_eq!(descriptor.filename_count, 0);
    assert!(descriptor.line_comment.as_bytes().is_empty());
    assert!(descriptor.block_comment_start.as_bytes().is_empty());
    assert!(descriptor.block_comment_end.as_bytes().is_empty());
    assert!(descriptor.brackets.is_null());
    assert_eq!(descriptor.bracket_count, 0);
    for query in [
        descriptor.highlights_query,
        descriptor.injections_query,
        descriptor.locals_query,
        descriptor.tags_query,
    ] {
        assert!(query.as_bytes().is_empty());
    }
    assert_eq!(descriptor.id.to_str(), Some("minimal"));
    assert_eq!(descriptor.display_name.to_str(), Some("Minimal"));
    assert_eq!(
        descriptor.grammar_abi_version,
        PluginAbi::GRAMMAR_ABI_VERSION
    );
    let get_grammar = descriptor.get_grammar.expect("get_grammar callback");
    let expected_grammar: unsafe extern "C" fn() -> *const c_void = SpecGrammar::grammar;
    assert!(std::ptr::fn_addr_eq(get_grammar, expected_grammar));
}

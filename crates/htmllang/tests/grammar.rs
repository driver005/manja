use std::ffi::c_void;

use abi::PluginAbi;

use crate::LanguagePlugin;
use crate::consts::{GRAMMAR, QUERIES};
use crate::grammar::GrammarCallbacks;
use crate::support::TestView;

#[test]
fn grammar_callback_returns_stable_compatible_grammar() {
    // SAFETY: callback returns the official static grammar pointer.
    let raw = unsafe { GrammarCallbacks::grammar() };
    // SAFETY: callback returns the official static grammar pointer.
    let raw_again = unsafe { GrammarCallbacks::grammar() };
    assert!(!raw.is_null());
    assert_eq!(raw, raw_again);
    let expected_grammar: unsafe extern "C" fn() -> *const c_void = GrammarCallbacks::grammar;
    assert!(std::ptr::fn_addr_eq(GRAMMAR, expected_grammar));
    // SAFETY: GRAMMAR points to the same static grammar callback.
    assert_eq!(unsafe { GRAMMAR() }, raw);

    assert_eq!(PluginAbi::GRAMMAR_ABI_VERSION, 15);
    assert_eq!(tree_sitter::LANGUAGE_VERSION, 15);
    let language = TestView::language_from_descriptor(LanguagePlugin::language());
    let grammar_abi = language.abi_version();
    assert!(
        (tree_sitter::MIN_COMPATIBLE_LANGUAGE_VERSION..=PluginAbi::GRAMMAR_ABI_VERSION as usize)
            .contains(&grammar_abi),
        "grammar ABI {grammar_abi} is outside tree-sitter compatible range"
    );
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&language)
        .expect("pinned grammar is accepted by tree-sitter");
}

#[test]
fn descriptor_queries_match_sources_and_compile() {
    let descriptor = LanguagePlugin::language();
    let get_grammar = descriptor.get_grammar.expect("get_grammar callback");
    // SAFETY: callback returns the official static grammar pointer.
    let raw = unsafe { get_grammar() };
    // SAFETY: callback returns the official static grammar pointer.
    assert_eq!(raw, unsafe { GrammarCallbacks::grammar() });
    assert!(!raw.is_null());
    let language = TestView::language_from_descriptor(descriptor);

    for (kind, expected, actual) in [
        (
            "highlights",
            QUERIES.highlights,
            descriptor.highlights_query,
        ),
        (
            "injections",
            QUERIES.injections,
            descriptor.injections_query,
        ),
        ("locals", QUERIES.locals, descriptor.locals_query),
        ("tags", QUERIES.tags, descriptor.tags_query),
    ] {
        TestView::assert_query_field(expected, actual);
        let source = actual.to_str().expect("query UTF-8");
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

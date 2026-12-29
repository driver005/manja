use std::path::Path;

use crate::consts::{
    BLOCK_COMMENT, BRACKETS, DISPLAY_NAME, EXTENSIONS, FILENAMES, GRAMMAR, LANGUAGE_ID,
    LICENSE_FILE, LINE_COMMENT, PLUGIN_ID, PLUGIN_VERSION, QUERIES, UPSTREAM_COMMIT,
    UPSTREAM_REPOSITORY, UPSTREAM_VERSION,
};
use crate::grammar::GrammarCallbacks;
use crate::support::TestView;

struct ConstsView;

impl ConstsView {
    fn assert_query(source: Option<crate::QuerySource>, expected_path: Option<&str>) {
        match expected_path {
            Some(path) => {
                let source = source.expect("expected query source");
                assert_eq!(source.path, path);
                TestView::assert_query_provenance(&source);
                assert!(!source.text.trim().is_empty());
            }
            None => assert!(source.is_none()),
        }
    }

    fn bracket_pairs() -> Vec<(String, String)> {
        BRACKETS
            .iter()
            .map(|pair| {
                (
                    pair.open.to_str().expect("open bracket UTF-8").to_owned(),
                    pair.close.to_str().expect("close bracket UTF-8").to_owned(),
                )
            })
            .collect()
    }
}

#[test]
fn plugin_and_language_constants_match_expected_metadata() {
    assert_eq!(PLUGIN_VERSION, env!("CARGO_PKG_VERSION"));
    assert_eq!(PLUGIN_ID, "language.rust");
    assert_eq!(LANGUAGE_ID, "rust");
    assert_eq!(DISPLAY_NAME, "Rust");
    assert_eq!(
        TestView::strings(EXTENSIONS.as_ptr(), EXTENSIONS.len()),
        vec!["rs".to_owned()]
    );
    assert_eq!(
        TestView::strings(FILENAMES.as_ptr(), FILENAMES.len()),
        Vec::<String>::new()
    );
    assert_eq!(LINE_COMMENT, Some("//"));
    assert_eq!(BLOCK_COMMENT, Some(("/*", "*/")));
    assert_eq!(
        ConstsView::bracket_pairs(),
        vec![
            ("(".to_owned(), ")".to_owned()),
            ("[".to_owned(), "]".to_owned()),
            ("{".to_owned(), "}".to_owned())
        ]
    );
}

#[test]
fn upstream_provenance_and_license_file_match_expected_values() {
    assert_eq!(
        UPSTREAM_REPOSITORY,
        "https://github.com/tree-sitter/tree-sitter-rust"
    );
    assert_eq!(UPSTREAM_VERSION, "tree-sitter-rust 0.24.2");
    assert_eq!(UPSTREAM_COMMIT, "e2bee853694a1d3e0f6ef308fe3674542fec95d7");
    assert_eq!(LICENSE_FILE, "assets/licenses/rust.LICENSE");
    assert!(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(LICENSE_FILE)
            .is_file(),
        "bundled license file must exist"
    );
}

#[test]
fn query_set_constants_hold_expected_sources_with_provenance() {
    ConstsView::assert_query(QUERIES.highlights, Some("queries/highlights.scm"));
    ConstsView::assert_query(QUERIES.injections, Some("queries/injections.scm"));
    ConstsView::assert_query(QUERIES.locals, None);
    ConstsView::assert_query(QUERIES.tags, Some("queries/tags.scm"));
}

#[test]
fn grammar_constant_points_to_callback() {
    assert!(std::ptr::fn_addr_eq(
        GRAMMAR,
        GrammarCallbacks::grammar as unsafe extern "C" fn() -> *const std::ffi::c_void
    ));
    // SAFETY: the callback returns the official static grammar pointer.
    assert!(!unsafe { GRAMMAR() }.is_null());
}

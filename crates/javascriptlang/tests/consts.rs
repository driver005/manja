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
    assert_eq!(PLUGIN_ID, "language.javascript");
    assert_eq!(LANGUAGE_ID, "javascript");
    assert_eq!(DISPLAY_NAME, "JavaScript");
    assert_eq!(
        TestView::strings(EXTENSIONS.as_ptr(), EXTENSIONS.len()),
        vec![
            "js".to_owned(),
            "mjs".to_owned(),
            "cjs".to_owned(),
            "jsx".to_owned()
        ]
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
        "https://github.com/tree-sitter/tree-sitter-javascript"
    );
    assert_eq!(UPSTREAM_VERSION, "tree-sitter-javascript 0.25.0");
    assert_eq!(UPSTREAM_COMMIT, "44c892e0be055ac465d5eeddae6d3e194424e7de");
    assert_eq!(LICENSE_FILE, "assets/licenses/javascript.LICENSE");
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
    ConstsView::assert_query(QUERIES.locals, Some("queries/locals.scm"));
    ConstsView::assert_query(QUERIES.tags, None);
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

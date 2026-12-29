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
    assert_eq!(PLUGIN_ID, "language.markdown");
    assert_eq!(LANGUAGE_ID, "markdown");
    assert_eq!(DISPLAY_NAME, "Markdown");
    assert_eq!(
        TestView::strings(EXTENSIONS.as_ptr(), EXTENSIONS.len()),
        vec![
            "md".to_owned(),
            "markdown".to_owned(),
            "mdown".to_owned(),
            "mkd".to_owned()
        ]
    );
    assert_eq!(
        TestView::strings(FILENAMES.as_ptr(), FILENAMES.len()),
        Vec::<String>::new()
    );
    assert_eq!(LINE_COMMENT, None);
    assert_eq!(BLOCK_COMMENT, Some(("<!--", "-->")));
    assert_eq!(
        ConstsView::bracket_pairs(),
        vec![
            ("[".to_owned(), "]".to_owned()),
            ("(".to_owned(), ")".to_owned())
        ]
    );
}

#[test]
fn upstream_provenance_and_license_file_match_expected_values() {
    assert_eq!(
        UPSTREAM_REPOSITORY,
        "https://github.com/tree-sitter-grammars/tree-sitter-markdown"
    );
    assert_eq!(UPSTREAM_VERSION, "tree-sitter-md 0.5.4");
    assert_eq!(UPSTREAM_COMMIT, "41ff24a6c775492c543b09228aeb98d1cd2b3a0f");
    assert_eq!(LICENSE_FILE, "assets/licenses/md.LICENSE");
    assert!(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(LICENSE_FILE)
            .is_file(),
        "bundled license file must exist"
    );
}

#[test]
fn query_set_constants_hold_expected_sources_with_provenance() {
    ConstsView::assert_query(
        QUERIES.highlights,
        Some("tree-sitter-markdown/queries/highlights.scm"),
    );
    ConstsView::assert_query(
        QUERIES.injections,
        Some("tree-sitter-markdown/queries/injections.scm"),
    );
    ConstsView::assert_query(QUERIES.locals, None);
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

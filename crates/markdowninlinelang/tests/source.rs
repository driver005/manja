use crate::source::QuerySource;

const SAMPLE: QuerySource = QuerySource::mit(
    "(identifier) @variable",
    "https://github.com/example/tree-sitter-demo",
    "tree-sitter-demo 1.2.3",
    "0123456789012345678901234567890123456789",
    "queries/highlights.scm",
    "assets/licenses/demo.LICENSE",
);

#[test]
fn mit_marks_sources_as_mit_and_preserves_metadata() {
    assert_eq!(SAMPLE.text, "(identifier) @variable");
    assert_eq!(
        SAMPLE.upstream,
        "https://github.com/example/tree-sitter-demo"
    );
    assert_eq!(SAMPLE.crate_version, "tree-sitter-demo 1.2.3");
    assert_eq!(SAMPLE.commit, "0123456789012345678901234567890123456789");
    assert_eq!(SAMPLE.path, "queries/highlights.scm");
    assert_eq!(SAMPLE.license, "MIT");
    assert_eq!(SAMPLE.license_file, "assets/licenses/demo.LICENSE");
}

#[test]
fn sources_support_copy_equality_and_debug() {
    let copied = SAMPLE;
    assert_eq!(copied, SAMPLE);
    let different = QuerySource::mit(
        "",
        SAMPLE.upstream,
        SAMPLE.crate_version,
        SAMPLE.commit,
        SAMPLE.path,
        SAMPLE.license_file,
    );
    assert_ne!(different, SAMPLE);
    let debug = format!("{SAMPLE:?}");
    assert!(debug.contains("MIT"));
    assert!(debug.contains("queries/highlights.scm"));
}

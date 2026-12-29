use std::ops::Range;

use abi::ManjaStatus;
use syntax::{HighlightId, HighlightSet, SyntaxError, SyntaxSession};

mod fixture;
use fixture::LanguageFixture;

#[test]
fn empty_query_and_empty_text_produce_empty_highlights() {
    let fixture = LanguageFixture::rust().with_query_text("", "", "", "");
    let source = "fn main() {}\n";
    let session = SyntaxSession::from_descriptor(&fixture.descriptor, 1, source).expect("session");
    let highlights = session
        .highlight_contiguous(source)
        .expect("empty highlights");
    assert!(highlights.is_empty());
    assert!(highlights.names().is_empty());
    assert!(highlights.spans().is_empty());

    let empty_session =
        SyntaxSession::from_descriptor(&fixture.descriptor, 1, "").expect("empty session");
    let empty_snapshot = empty_session.full_snapshot("").expect("empty snapshot");
    assert!(empty_snapshot.highlights().is_empty());
    assert!(
        empty_snapshot
            .highlights_in("", 0..0)
            .expect("empty range")
            .is_empty()
    );
}

#[test]
fn capture_filtering_keeps_only_public_semantic_names() {
    let query = "\
        (identifier) @variable\n\
        (identifier) @_hidden\n\
        (identifier) @none\n\
        (identifier) @injection.language\n\
        (identifier) @local.definition\n\
        (identifier) @comment\n";
    let fixture = LanguageFixture::rust().with_query_text(query, "", "", "");
    let source = "abc";
    let session = SyntaxSession::from_descriptor(&fixture.descriptor, 1, source).expect("session");
    let highlights = session
        .highlight_contiguous(source)
        .expect("filtered highlights");
    let names = highlights.names();
    assert!(names.iter().any(|name| name == "variable"));
    assert!(names.iter().any(|name| name == "comment"));
    assert!(!names.iter().any(|name| name == "_hidden"));
    assert!(!names.iter().any(|name| name == "none"));
    assert!(!names.iter().any(|name| name.starts_with("injection.")));
    assert!(!names.iter().any(|name| name.starts_with("local.")));
    assert_eq!(highlights.spans().len(), 2);
    assert!(
        highlights
            .spans()
            .iter()
            .all(|span| { span.start_byte == 0 && span.end_byte == 3 && span.highlight.0 < 2 })
    );
}

#[test]
fn repeated_names_are_interned_once_and_spans_sorted() {
    let query = "(identifier) @variable\n(integer_literal) @number\n";
    let fixture = LanguageFixture::rust().with_query_text(query, "", "", "");
    let source = "fn f() { let a = 1; let b = 2; }";
    let session = SyntaxSession::from_descriptor(&fixture.descriptor, 1, source).expect("session");
    let highlights = session.highlight_contiguous(source).expect("highlights");
    let variable_count = highlights
        .names()
        .iter()
        .filter(|name| name.as_str() == "variable")
        .count();
    assert_eq!(variable_count, 1);
    let number_count = highlights
        .names()
        .iter()
        .filter(|name| name.as_str() == "number")
        .count();
    assert_eq!(number_count, 1);
    assert!(!highlights.spans().is_empty());
    assert!(
        highlights
            .spans()
            .windows(2)
            .all(|pair| pair[0].start_byte <= pair[1].start_byte)
    );
    assert!(highlights.spans().iter().all(|span| {
        highlights.name(span.highlight).is_some()
            && span.start_byte < span.end_byte
            && span.end_byte <= source.len()
    }));
}

#[test]
fn highlight_range_clipping_clips_and_validates_boundaries() {
    let query = "(integer_literal) @number\n";
    let fixture = LanguageFixture::rust().with_query_text(query, "", "", "");
    let source = "fn é() { 42 }";
    let span_start = source.find("42").expect("number");
    let span_end = span_start + 2;
    let inside_unicode = source.find('é').expect("unicode") + 1;
    let session = SyntaxSession::from_descriptor(&fixture.descriptor, 1, source).expect("session");
    let snapshot = session.full_snapshot(source).expect("snapshot");
    let full = snapshot.highlight_contiguous(source).expect("full");
    assert_eq!(full.spans().len(), 1);
    assert_eq!(full.spans()[0].start_byte, span_start);
    assert_eq!(full.spans()[0].end_byte, span_end);

    let clipped = snapshot
        .highlights_in(source, span_start..span_end)
        .expect("clipped range");
    assert_eq!(clipped.spans(), full.spans());
    let empty = snapshot
        .highlights_in(source, 0..span_start)
        .expect("before span");
    assert!(empty.is_empty());

    assert_eq!(
        snapshot.highlights_in(source, inside_unicode..source.len()),
        Err(SyntaxError::InvalidRange {
            start: inside_unicode,
            end: source.len(),
            len: source.len(),
        })
    );
    assert_eq!(
        snapshot.highlights_in(source, source.len()..span_start),
        Err(SyntaxError::InvalidRange {
            start: source.len(),
            end: span_start,
            len: source.len(),
        })
    );
    let longer = format!("{source}!");
    assert_eq!(
        snapshot.highlight_contiguous(&longer),
        Err(SyntaxError::TextLengthMismatch {
            expected: source.len(),
            actual: longer.len(),
        })
    );
}

#[test]
fn spans_in_range_filters_and_clips_spans() {
    let query = "(identifier) @variable\n";
    let fixture = LanguageFixture::rust().with_query_text(query, "", "", "");
    let source = "abcdef";
    let session = SyntaxSession::from_descriptor(&fixture.descriptor, 1, source).expect("session");
    let set: HighlightSet = session.highlight_contiguous(source).expect("highlights");
    assert_eq!(set.spans().len(), 1);
    let id: HighlightId = set.spans()[0].highlight;
    assert_eq!(
        set.spans_in_range(1..3),
        vec![syntax::HighlightSpan {
            start_byte: 1,
            end_byte: 3,
            highlight: id,
        }]
    );
    assert!(set.spans_in_range(6..6).is_empty());
    assert!(set.spans_in_range(6..7).is_empty());
    assert!(set.spans_in_range(0..0).is_empty());
    assert!(set.spans_in_range(Range { start: 5, end: 2 }).is_empty());
    assert_eq!(set.spans_in_range(0..100).len(), 1);
    assert_eq!(set.spans_in_range(0..100)[0].end_byte, 6);
}

#[test]
fn invalid_ranges_and_mismatched_text_errors_have_status_codes() {
    let fixture = LanguageFixture::rust();
    let source = "fn main() {}\n";
    let session = SyntaxSession::from_descriptor(&fixture.descriptor, 1, source).expect("session");
    let error = session
        .snapshot(
            source,
            syntax::SnapshotOptions::visible(Range { start: 5, end: 2 }),
        )
        .expect_err("invalid range");
    assert_eq!(error.status_code(), ManjaStatus::INVALID_ARGUMENT);
}

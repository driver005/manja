use std::collections::{BTreeSet, HashSet};
use std::ops::Range;

use syntax::{
    HighlightId, HighlightSet, HighlightSpan, SnapshotOptions, SyntaxError, SyntaxSession,
    SyntaxSnapshot,
};

mod fixture;
use fixture::LanguageFixture;

#[test]
fn snapshot_options_defaults_visible_and_builders() {
    let full = SnapshotOptions::full();
    let default = SnapshotOptions::default();
    assert_eq!(default, full);
    assert_eq!(full.highlight_range, None);
    assert!(full.folds);
    assert!(full.outline);

    let visible = SnapshotOptions::visible(2..7);
    assert_eq!(visible.highlight_range, Some(2..7));
    assert!(!visible.folds);
    assert!(!visible.outline);
    assert!(format!("{visible:?}").contains("SnapshotOptions"));

    let custom = SnapshotOptions::default()
        .with_highlight_range(Some(1..4))
        .with_highlight_range(None)
        .with_folds(false)
        .with_outline(true);
    assert_eq!(custom.highlight_range, None);
    assert!(!custom.folds);
    assert!(custom.outline);
    assert_ne!(custom, full);
}

#[test]
fn snapshot_accessors_and_query_overrides() {
    let fixture = LanguageFixture::rust();
    let source = "fn helper(x: i32) -> i32 {\n    x + 1\n}\n";
    let session = SyntaxSession::from_descriptor(&fixture.descriptor, 7, source).expect("session");
    let snapshot = session.full_snapshot(source).expect("snapshot");
    assert_eq!(snapshot.version(), 7);
    assert_eq!(snapshot.language_id(), "rust");
    assert_eq!(snapshot.text_len(), source.len());
    assert!(!snapshot.has_errors());
    assert!(snapshot.matches_version(7));
    assert!(!snapshot.matches_version(8));
    assert_eq!(snapshot.tree().root_node().kind(), "source_file");
    assert!(!snapshot.highlights().is_empty());
    assert!(!snapshot.folds().is_empty());
    assert!(!snapshot.outline().is_empty());
    let first_span = snapshot.highlights().spans()[0];
    assert_eq!(
        snapshot.highlight_name(first_span.highlight),
        snapshot.highlights().name(first_span.highlight)
    );
    assert_eq!(snapshot.highlight_name(HighlightId(u32::MAX)), None);

    let debug = format!("{snapshot:?}");
    assert!(debug.contains("SyntaxSnapshot"));
    assert!(debug.contains("version: 7"));
    assert!(debug.contains("language_id: \"rust\""));
    assert!(debug.contains("text_len"));
    let cloned = snapshot.clone();
    assert_eq!(cloned.version(), snapshot.version());
    assert_eq!(cloned.language_id(), snapshot.language_id());

    let range_only = session
        .snapshot(
            source,
            SnapshotOptions::default()
                .with_highlight_range(Some(0..source.find('+').expect("plus")))
                .with_folds(false)
                .with_outline(false),
        )
        .expect("range snapshot");
    assert!(range_only.folds().is_empty());
    assert!(range_only.outline().is_empty());
    assert!(
        range_only
            .highlights()
            .spans()
            .iter()
            .all(|span| span.end_byte <= source.find('+').expect("plus"))
    );

    let no_highlights = session
        .snapshot(
            source,
            SnapshotOptions::default()
                .with_highlight_range(Some(0..0))
                .with_folds(true)
                .with_outline(true),
        )
        .expect("empty highlight range snapshot");
    assert!(no_highlights.highlights().is_empty());
    assert!(!no_highlights.folds().is_empty());
    assert!(!no_highlights.outline().is_empty());
}

#[test]
fn snapshot_reports_parse_errors_and_highlights_in_ranges() {
    let fixture = LanguageFixture::rust();
    let malformed = "fn broken( {\n";
    let session =
        SyntaxSession::from_descriptor(&fixture.descriptor, 1, malformed).expect("session");
    let snapshot = session.full_snapshot(malformed).expect("snapshot");
    assert!(snapshot.has_errors());
    assert!(format!("{snapshot:?}").contains("has_errors: true"));

    let source = "fn first() -> i32 {\n    1\n}\nfn second() -> i32 {\n    2\n}\n";
    let session = SyntaxSession::from_descriptor(&fixture.descriptor, 2, source).expect("session");
    let snapshot = session.full_snapshot(source).expect("snapshot");
    let split = source.find("fn second").expect("second");
    let visible = snapshot
        .highlights_in(source, 0..split)
        .expect("visible highlights");
    assert!(!visible.is_empty());
    assert!(visible.spans().iter().all(|span| span.end_byte <= split));
    assert!(
        visible.spans().len() < snapshot.highlights().spans().len()
            || snapshot
                .highlights()
                .spans()
                .iter()
                .all(|span| span.end_byte <= split)
    );

    let empty = snapshot
        .highlights_in(source, 0..0)
        .expect("empty range highlights");
    assert!(empty.is_empty());

    assert_eq!(
        snapshot.highlights_in("shorter", 0..1),
        Err(SyntaxError::TextLengthMismatch {
            expected: source.len(),
            actual: "shorter".len(),
        })
    );
    assert_eq!(
        snapshot.highlights_in(source, Range { start: 5, end: 2 }),
        Err(SyntaxError::InvalidRange {
            start: 5,
            end: 2,
            len: source.len(),
        })
    );
    assert_eq!(
        snapshot.highlights_in(source, 0..source.len() + 1),
        Err(SyntaxError::InvalidRange {
            start: 0,
            end: source.len() + 1,
            len: source.len(),
        })
    );

    let contiguous = snapshot
        .highlight_contiguous(source)
        .expect("contiguous highlights");
    assert!(!contiguous.is_empty());
    assert_eq!(
        snapshot.highlight_contiguous("x"),
        Err(SyntaxError::TextLengthMismatch {
            expected: source.len(),
            actual: 1,
        })
    );
}

#[test]
fn snapshots_survive_dropping_source_session_and_text() {
    let fixture = LanguageFixture::rust();
    let owned = "fn main() {\n    let x = 1;\n}\n".to_owned();
    let snapshot: SyntaxSnapshot = {
        let session =
            SyntaxSession::from_descriptor(&fixture.descriptor, 3, &owned).expect("session");
        session
            .snapshot(&owned, SnapshotOptions::full())
            .expect("snapshot")
    };
    assert_eq!(snapshot.version(), 3);
    assert_eq!(
        snapshot
            .highlight_contiguous(&owned)
            .expect("highlights after drop")
            .names(),
        snapshot
            .highlight_contiguous(&owned)
            .expect("repeat")
            .names()
    );
}

#[test]
fn highlight_set_and_span_helpers() {
    let fixture = LanguageFixture::rust();
    let source = "fn main() { let value = 1; }\n";
    let session = SyntaxSession::from_descriptor(&fixture.descriptor, 1, source).expect("session");
    let snapshot = session.full_snapshot(source).expect("snapshot");
    let highlights: &HighlightSet = snapshot.highlights();
    assert!(!highlights.is_empty());
    assert!(!highlights.names().is_empty());
    assert!(!highlights.spans().is_empty());
    assert!(highlights.name(HighlightId(0)).is_some());
    assert_eq!(highlights.name(HighlightId(100_000)), None);
    assert!(format!("{highlights:?}").contains("HighlightSet"));
    assert_eq!(highlights.clone(), *highlights);

    let empty = HighlightSet::default();
    assert!(empty.is_empty());
    assert!(empty.names().is_empty());
    assert!(empty.spans().is_empty());
    assert_eq!(empty.name(HighlightId(0)), None);
    assert!(empty.spans_in_range(0..10).is_empty());

    for span in highlights.spans() {
        assert!(span.start_byte < span.end_byte);
    }
    let subset: Vec<HighlightSpan> = highlights
        .spans_in_range(3..source.len() - 2)
        .into_iter()
        .collect();
    assert!(!subset.is_empty());
    for span in &subset {
        assert!(span.start_byte >= 3);
        assert!(span.end_byte <= source.len() - 2);
    }
    let clipped = highlights.spans_in_range(0..1);
    assert!(clipped.iter().all(|span| span.end_byte <= 1));

    let mut ids = BTreeSet::new();
    let mut hashed = HashSet::new();
    for span in highlights.spans() {
        ids.insert(span.highlight);
        hashed.insert(span.highlight);
        assert_eq!(span.clone(), *span);
    }
    assert_eq!(ids.len(), hashed.len());
    assert!(HighlightId(0) < HighlightId(1));

    let left = HighlightSpan {
        start_byte: 0,
        end_byte: 3,
        highlight: HighlightId(1),
    };
    let right = HighlightSpan {
        start_byte: 1,
        end_byte: 3,
        highlight: HighlightId(1),
    };
    assert!(left < right);
    assert!(format!("{left:?}").contains("HighlightSpan"));
}

#[test]
fn snapshot_error_paths_and_invalid_text_lengths() {
    let fixture = LanguageFixture::rust();
    let source = "fn main() {}\n";
    let session = SyntaxSession::from_descriptor(&fixture.descriptor, 1, source).expect("session");
    assert_eq!(
        session
            .snapshot("short", SnapshotOptions::full())
            .expect_err("short text"),
        SyntaxError::TextLengthMismatch {
            expected: source.len(),
            actual: 5,
        }
    );
    assert_eq!(
        session
            .snapshot(source, SnapshotOptions::visible(Range { start: 5, end: 2 }))
            .expect_err("reversed range"),
        SyntaxError::InvalidRange {
            start: 5,
            end: 2,
            len: source.len(),
        }
    );
    assert_eq!(
        session
            .snapshot(source, SnapshotOptions::visible(0..source.len() + 1))
            .expect_err("out of bounds range"),
        SyntaxError::InvalidRange {
            start: 0,
            end: source.len() + 1,
            len: source.len(),
        }
    );

    let snapshot = session.full_snapshot(source).expect("snapshot");
    let _: Range<usize> = 0..source.len();
    assert!(snapshot.matches_version(1));
}

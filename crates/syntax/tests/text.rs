use std::borrow::Cow;

use floem_rope::Rope;
use syntax::{LineColumn, TextSnapshot};

#[test]
fn line_column_constructors_and_ordering() {
    let origin = LineColumn::default();
    assert_eq!(origin, LineColumn::new(0, 0));
    assert_eq!(origin.row, 0);
    assert_eq!(origin.column, 0);
    let first = LineColumn::new(0, 1);
    let second = LineColumn::new(1, 0);
    assert!(origin < first);
    assert!(first < second);
    assert_eq!(first, first);
    let mut set = std::collections::HashSet::new();
    set.insert(origin);
    set.insert(first);
    assert!(set.contains(&LineColumn::new(0, 1)));
    assert!(format!("{second:?}").contains("LineColumn"));
}

#[test]
fn str_text_snapshot_methods_and_clamping() {
    let text = "alpha\nbeta";
    assert_eq!(TextSnapshot::len(text), 10);
    assert!(!TextSnapshot::is_empty(text));
    assert!(TextSnapshot::is_empty(""));
    assert_eq!(TextSnapshot::slice_to_cow(text, 0..5).as_ref(), "alpha");
    assert!(matches!(
        TextSnapshot::slice_to_cow(text, 6..10),
        Cow::Borrowed("beta")
    ));
    assert_eq!(TextSnapshot::point_at(text, 0), LineColumn::new(0, 0));
    assert_eq!(TextSnapshot::point_at(text, 5), LineColumn::new(0, 5));
    assert_eq!(TextSnapshot::point_at(text, 6), LineColumn::new(1, 0));
    assert_eq!(TextSnapshot::point_at(text, 10), LineColumn::new(1, 4));
    assert_eq!(TextSnapshot::point_at(text, 100), LineColumn::new(1, 4));
    assert!(TextSnapshot::is_char_boundary(text, 0));
    assert!(TextSnapshot::is_char_boundary(text, 10));
    assert!(!TextSnapshot::is_char_boundary(text, 11));
}

#[test]
fn string_text_snapshot_delegates_to_str() {
    let text = "héllo\nworld".to_owned();
    let borrowed: &str = text.as_str();
    assert_eq!(TextSnapshot::len(&text), TextSnapshot::len(borrowed));
    assert_eq!(
        TextSnapshot::slice_to_cow(&text, 0..6).as_ref(),
        &borrowed[0..6]
    );
    for offset in 0..=text.len() + 1 {
        assert_eq!(
            TextSnapshot::is_char_boundary(&text, offset),
            TextSnapshot::is_char_boundary(borrowed, offset)
        );
        assert_eq!(
            TextSnapshot::point_at(&text, offset),
            TextSnapshot::point_at(borrowed, offset)
        );
    }
}

#[test]
fn rope_text_snapshot_matches_str() {
    let source = "one\ntwo\nthree";
    let rope = Rope::from(source);
    assert_eq!(TextSnapshot::len(&rope), source.len());
    assert!(!TextSnapshot::is_empty(&rope));
    assert!(TextSnapshot::is_empty(&Rope::default()));
    assert_eq!(
        TextSnapshot::slice_to_cow(&rope, 4..7).as_ref(),
        &source[4..7]
    );
    for offset in 0..=source.len() {
        assert_eq!(
            TextSnapshot::is_char_boundary(&rope, offset),
            TextSnapshot::is_char_boundary(source, offset)
        );
        assert_eq!(
            TextSnapshot::point_at(&rope, offset),
            TextSnapshot::point_at(source, offset)
        );
    }
    assert_eq!(TextSnapshot::point_at(&rope, 1000), LineColumn::new(2, 5));
}

#[test]
fn unicode_boundaries_and_multiline_columns() {
    let text = "é\n漢字\r\nz";
    let bytes = text.len();
    let rope = Rope::from(text);
    for (offset, expected) in [
        (0, true),
        (1, false),
        (2, true),
        (3, true),
        (4, false),
        (5, false),
        (6, true),
        (7, false),
        (8, false),
        (9, true),
        (10, true),
        (11, true),
        (12, true),
    ] {
        assert_eq!(
            TextSnapshot::is_char_boundary(text, offset),
            expected,
            "str offset {offset}"
        );
        assert_eq!(
            TextSnapshot::is_char_boundary(&rope, offset),
            expected,
            "rope offset {offset}"
        );
    }
    assert!(!TextSnapshot::is_char_boundary(&rope, bytes + 1));
    for (offset, expected) in [
        (0, LineColumn::new(0, 0)),
        (2, LineColumn::new(0, 2)),
        (3, LineColumn::new(1, 0)),
        (6, LineColumn::new(1, 3)),
        (9, LineColumn::new(1, 6)),
        (10, LineColumn::new(1, 7)),
        (11, LineColumn::new(2, 0)),
        (12, LineColumn::new(2, 1)),
        (100, LineColumn::new(2, 1)),
    ] {
        assert_eq!(TextSnapshot::point_at(text, offset), expected);
        assert_eq!(TextSnapshot::point_at(&rope, offset), expected);
    }
}

#[test]
fn text_snapshot_is_object_safe() {
    let owned = "abc\ndef".to_owned();
    let view: &dyn TextSnapshot = &owned;
    assert_eq!(view.len(), 7);
    assert!(!view.is_empty());
    assert_eq!(view.slice_to_cow(4..7).as_ref(), "def");
    assert!(view.is_char_boundary(3));
    assert_eq!(view.point_at(5), LineColumn::new(1, 1));
}

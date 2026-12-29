use super::*;
use editor::{Mode, SelectionInfo};

#[test]
fn find_matches_literals_with_offsets_and_case_option() {
    let text = "one two one ONE";
    assert_eq!(
        find_matches(text, "one", true),
        vec![TextRange::new(0, 3), TextRange::new(8, 11)]
    );
    assert_eq!(
        find_matches(text, "one", false),
        vec![
            TextRange::new(0, 3),
            TextRange::new(8, 11),
            TextRange::new(12, 15)
        ]
    );
    assert_eq!(find_matches("héllo héllo", "é", true).len(), 2);
}

#[test]
fn find_results_next_previous_wrap() {
    let mut results = FindResults::new("a a a a", "a", true);
    assert_eq!(results.len(), 4);
    assert_eq!(results.current_ordinal(), Some(1));
    assert_eq!(results.current_range(), Some(TextRange::new(0, 1)));

    assert_eq!(results.next(), Some(TextRange::new(2, 3)));
    assert_eq!(results.current_ordinal(), Some(2));
    assert_eq!(results.next(), Some(TextRange::new(4, 5)));
    assert_eq!(results.next(), Some(TextRange::new(6, 7)));
    assert_eq!(results.next(), Some(TextRange::new(0, 1)), "wraps forward");
    assert_eq!(results.current_ordinal(), Some(1));
    assert_eq!(
        results.previous(),
        Some(TextRange::new(6, 7)),
        "wraps backward"
    );
    assert_eq!(results.current_ordinal(), Some(4));
}

#[test]
fn empty_and_no_match_queries_clear_results() {
    let mut empty = FindResults::new("abc", "", true);
    assert_eq!(empty.len(), 0);
    assert_eq!(empty.current_range(), None);
    assert_eq!(empty.next(), None);
    assert_eq!(empty.previous(), None);

    let mut none = FindResults::new("abc", "zzz", true);
    assert_eq!(none.len(), 0);
    assert_eq!(none.current_ordinal(), None);
    assert_eq!(none.next(), None);
    assert_eq!(none.previous(), None);
}

#[test]
fn selecting_match_is_exact_and_does_not_change_version() {
    let mut editor = Editor::new("alpha beta gamma");
    let version = editor.version();
    let range = TextRange::new(6, 10); // "beta"
    let selected = select_match(&mut editor, range);
    assert_eq!(selected, range);
    assert_eq!(editor.text_in_range(selected).as_ref(), "beta");
    assert_eq!(editor.selection().ranges, vec![range]);
    assert_eq!(
        editor.version(),
        version,
        "selection must not reparse syntax"
    );

    let mut unicode = Editor::new("é test");
    let range = TextRange::new(0, "é".len());
    let selected = select_match(&mut unicode, range);
    assert_eq!(selected, range);
    assert_eq!(unicode.text_in_range(selected).as_ref(), "é");
}

#[test]
fn selection_snapshot_restores_normal_visual_and_insert_modes() {
    let mut editor = Editor::new("one two\nthree");
    editor.set_cursor(4);
    editor.set_mode(Mode::Insert);
    editor.set_cursor(4);
    let snapshot = SelectionSnapshot::capture(&editor);

    select_match(&mut editor, TextRange::new(0, 3));
    assert!(editor.mode().is_visual());
    snapshot.restore(&mut editor);
    assert_eq!(editor.mode(), Mode::Insert);
    assert_eq!(editor.cursor_offset(), 4);
    assert!(editor.selection().ranges.is_empty());

    editor.set_mode(Mode::Normal);
    editor.select_with_mode(0, 2, VisualMode::Character);
    let before = SelectionSnapshot::capture(&editor);
    let expected: SelectionInfo = editor.selection();
    select_match(&mut editor, TextRange::new(4, 7));
    assert_eq!(editor.selection().ranges, vec![TextRange::new(4, 7)]);
    before.restore(&mut editor);
    assert_eq!(editor.selection(), expected);
    assert_eq!(editor.version(), 0);
}

#[test]
fn find_results_expose_matches_and_empty_state() {
    let results = FindResults::new("a\nb\na", "a", true);
    assert_eq!(
        results.matches(),
        &[TextRange::new(0, 1), TextRange::new(4, 5)]
    );
    assert_eq!(results.len(), 2);

    let empty = FindResults::empty();
    assert!(empty.matches().is_empty());
    assert_eq!(empty.len(), 0);
    assert_eq!(empty.current_ordinal(), None);
    assert_eq!(empty.current_range(), None);
}

#[test]
fn find_matches_is_non_overlapping_and_handles_empty_queries() {
    assert_eq!(
        find_matches("aaaa", "aa", true),
        vec![TextRange::new(0, 2), TextRange::new(2, 4)]
    );
    assert_eq!(
        find_matches("AaA", "a", false),
        vec![
            TextRange::new(0, 1),
            TextRange::new(1, 2),
            TextRange::new(2, 3)
        ]
    );
    assert!(find_matches("abc", "", true).is_empty());
    assert!(find_matches("abc", "", false).is_empty());
}

#[test]
fn visual_head_for_range_uses_last_character_start() {
    let editor = Editor::new("alpha");
    assert_eq!(visual_head_for_range(&editor, TextRange::new(1, 4)), 3);
    assert_eq!(visual_head_for_range(&editor, TextRange::new(1, 2)), 1);

    let unicode = Editor::new("éa");
    assert_eq!(visual_head_for_range(&unicode, TextRange::new(0, 3)), 2);
    assert_eq!(visual_head_for_range(&unicode, TextRange::new(0, 1)), 0);
}

#[test]
fn selection_snapshot_restores_normal_mode_without_visual_selection() {
    let mut editor = Editor::new("one two\nthree");
    editor.set_cursor(4);
    let snapshot = SelectionSnapshot::capture(&editor);

    select_match(&mut editor, TextRange::new(0, 3));
    assert!(editor.mode().is_visual());
    snapshot.restore(&mut editor);
    assert_eq!(editor.mode(), Mode::Normal);
    assert_eq!(editor.cursor_offset(), 4);
    assert!(editor.selection().ranges.is_empty());
}

use editor::{Editor, Mode, SearchOptions, StaleSearchMatch, TextPosition, TextRange, VisualMode};

const SENSITIVE: SearchOptions = SearchOptions::new(true, false);
const SENSITIVE_WRAP: SearchOptions = SearchOptions::new(true, true);
const INSENSITIVE: SearchOptions = SearchOptions::new(false, false);
const INSENSITIVE_WRAP: SearchOptions = SearchOptions::new(false, true);

#[test]
fn search_next_previous_and_wrap_for_ascii() {
    let editor = Editor::new("Alpha beta alpha BETA alpha");
    let found = editor.find_next("alpha", 0, SENSITIVE).unwrap();
    assert_eq!(found.range, TextRange::new(11, 16));
    assert_eq!(
        found.start,
        TextPosition {
            line: 0,
            byte_column: 11
        }
    );
    assert_eq!(
        found.end,
        TextPosition {
            line: 0,
            byte_column: 16
        }
    );
    assert_eq!(found.version, 0);
    assert!(!found.is_stale(editor.version()));

    assert_eq!(
        editor.find_next("alpha", 16, SENSITIVE).unwrap().range,
        TextRange::new(22, 27)
    );
    assert!(editor.find_next("alpha", 27, SENSITIVE).is_none());
    assert_eq!(
        editor.find_next("alpha", 27, SENSITIVE_WRAP).unwrap().range,
        TextRange::new(11, 16)
    );
    assert_eq!(
        editor
            .find_next("alpha", 999, SENSITIVE_WRAP)
            .unwrap()
            .range,
        TextRange::new(11, 16)
    );

    assert_eq!(
        editor.find_previous("alpha", 27, SENSITIVE).unwrap().range,
        TextRange::new(22, 27)
    );
    assert_eq!(
        editor.find_previous("alpha", 22, SENSITIVE).unwrap().range,
        TextRange::new(11, 16)
    );
    assert_eq!(
        editor.find_previous("alpha", 16, SENSITIVE).unwrap().range,
        TextRange::new(11, 16)
    );
    assert!(editor.find_previous("alpha", 16, SENSITIVE).is_some());
    assert!(editor.find_previous("alpha", 0, SENSITIVE).is_none());
    assert_eq!(
        editor
            .find_previous("alpha", 0, SENSITIVE_WRAP)
            .unwrap()
            .range,
        TextRange::new(22, 27)
    );

    // Inclusive boundary checks.
    assert_eq!(
        editor.find_next("Alpha", 0, SENSITIVE).unwrap().range,
        TextRange::new(0, 5)
    );
    assert_eq!(
        editor.find_previous("Alpha", 5, SENSITIVE).unwrap().range,
        TextRange::new(0, 5)
    );
}

#[test]
fn search_case_sensitive_and_insensitive() {
    let editor = Editor::new("Alpha beta alpha BETA alpha");
    assert_eq!(
        editor
            .find_all("alpha", SENSITIVE)
            .into_iter()
            .map(|found| found.range)
            .collect::<Vec<_>>(),
        vec![TextRange::new(11, 16), TextRange::new(22, 27),]
    );
    assert_eq!(
        editor
            .find_all("alpha", INSENSITIVE)
            .into_iter()
            .map(|found| found.range)
            .collect::<Vec<_>>(),
        vec![
            TextRange::new(0, 5),
            TextRange::new(11, 16),
            TextRange::new(22, 27),
        ]
    );
    assert_eq!(
        editor
            .find_all("beta", INSENSITIVE)
            .into_iter()
            .map(|found| found.range)
            .collect::<Vec<_>>(),
        vec![TextRange::new(6, 10), TextRange::new(17, 21)]
    );
    assert!(editor.find_all("Beta", SENSITIVE).is_empty());
    assert_eq!(editor.find_all("Beta", INSENSITIVE).len(), 2);
    assert_eq!(
        editor.find_next("beta", 0, INSENSITIVE_WRAP).unwrap().range,
        TextRange::new(6, 10)
    );
}

#[test]
fn search_unicode_case_insensitive_and_multiline() {
    let editor = Editor::new("Café au lait\nCAFÉ");
    let matches = editor.find_all("café", INSENSITIVE);
    assert_eq!(matches.len(), 2);
    assert_eq!(matches[0].range, TextRange::new(0, 5));
    assert_eq!(editor.text_in_range(matches[0].range), "Café");
    assert_eq!(matches[1].range, TextRange::new(14, 19));
    assert_eq!(editor.text_in_range(matches[1].range), "CAFÉ");
    assert_eq!(
        matches[1].start,
        TextPosition {
            line: 1,
            byte_column: 0
        }
    );
    assert_eq!(
        matches[1].end,
        TextPosition {
            line: 1,
            byte_column: 5
        }
    );

    let greek = Editor::new("Ωmega ωMEGA");
    let matches = greek.find_all("ωmega", INSENSITIVE);
    assert_eq!(matches.len(), 2);
    assert_eq!(greek.text_in_range(matches[0].range), "Ωmega");
    assert_eq!(greek.text_in_range(matches[1].range), "ωMEGA");

    let multiline = Editor::new("first\nsecond\nthird");
    let found = multiline.find_next("second\nthird", 0, SENSITIVE).unwrap();
    assert_eq!(found.range, TextRange::new(6, 18));
    assert_eq!(
        found.start,
        TextPosition {
            line: 1,
            byte_column: 0
        }
    );
    assert_eq!(
        found.end,
        TextPosition {
            line: 2,
            byte_column: 5
        }
    );
    assert_eq!(
        multiline
            .find_previous("second\nthird", 18, SENSITIVE)
            .unwrap()
            .range,
        TextRange::new(6, 18)
    );
    assert_eq!(multiline.find_all("\n", SENSITIVE).len(), 2);

    // Simple lowercase equivalence does not do full case folding.
    let sharp_s = Editor::new("ß");
    assert!(sharp_s.find_all("ss", INSENSITIVE).is_empty());
    assert!(sharp_s.find_all("SS", INSENSITIVE).is_empty());
    assert_eq!(Editor::new("SS").find_all("ss", INSENSITIVE).len(), 1);
}

#[test]
fn search_empty_query_no_match_and_iteration() {
    let editor = Editor::new("abc abc");
    assert!(editor.find_all("", SENSITIVE).is_empty());
    assert!(editor.find_next("", 0, SENSITIVE_WRAP).is_none());
    assert!(editor.find_previous("", 7, SENSITIVE_WRAP).is_none());
    assert_eq!(editor.search_iter("", SENSITIVE).count(), 0);

    assert!(editor.find_next("zzz", 0, SENSITIVE).is_none());
    assert!(editor.find_next("zzz", 0, SENSITIVE_WRAP).is_none());
    assert!(editor.find_previous("zzz", 7, SENSITIVE_WRAP).is_none());

    let empty = Editor::new("");
    assert!(empty.find_next("a", 0, SENSITIVE_WRAP).is_none());
    assert!(empty.find_previous("a", 0, SENSITIVE_WRAP).is_none());

    let mut iter = editor.search_iter("abc", SENSITIVE);
    assert_eq!(iter.version(), 0);
    assert_eq!(iter.next().unwrap().range, TextRange::new(0, 3));
    assert_eq!(iter.next().unwrap().range, TextRange::new(4, 7));
    assert!(iter.next().is_none());

    let bounded: Vec<_> = editor.search_iter("abc", SENSITIVE).take(1).collect();
    assert_eq!(bounded.len(), 1);
    assert_eq!(bounded[0].range, TextRange::new(0, 3));
}

#[test]
fn search_selection_helpers_and_stale_matches() {
    let mut editor = Editor::new("foo bar foo");
    let found = editor.find_next("bar", 0, SENSITIVE).unwrap();
    let result = editor.select_search_match(&found).unwrap();
    assert!(!result.changed);
    assert_eq!(result.version, 0);
    assert_eq!(editor.mode(), Mode::Visual(VisualMode::Character));
    assert_eq!(editor.selection().ranges, vec![TextRange::new(4, 7)]);
    assert_eq!(editor.selected_text(), "bar");

    // Replacing the selection through the existing edit path.
    let result = editor.replace_selection("BAZ");
    assert!(result.changed);
    assert_eq!(text_of(&editor), "foo BAZ foo");
    assert_eq!(editor.mode(), Mode::Insert);
    assert_eq!(editor.version(), 1);

    // The old match is stale after the edit and cannot be applied.
    assert!(found.is_stale(editor.version()));
    assert_eq!(
        editor.select_search_match(&found),
        Err(StaleSearchMatch {
            match_version: 0,
            current_version: 1
        })
    );

    // Fresh search at the new version is selectable.
    let fresh = editor.find_next("foo", 0, SENSITIVE).unwrap();
    assert_eq!(fresh.version, 1);
    editor.set_mode(Mode::Normal);
    editor.select_search_match(&fresh).unwrap();
    assert_eq!(editor.selection().ranges, vec![TextRange::new(0, 3)]);
    assert_eq!(editor.selected_text(), "foo");

    // Deleting through the selection helper.
    editor.set_mode(Mode::Insert);
    editor.select_range(TextRange::new(0, 3));
    let result = editor.replace_selection("");
    assert!(result.changed);
    assert_eq!(text_of(&editor), " BAZ foo");

    // Selection text across blockwise ranges.
    let mut block = Editor::new("abcd\nwxyz");
    block.select_with_mode(1, 7, VisualMode::Blockwise);
    assert_eq!(block.selected_text(), "bcxy");
}

fn text_of(editor: &Editor) -> String {
    editor.text()
}

#[test]
fn search_kmp_backtracks_case_insensitively_and_handles_boundaries() {
    let editor = Editor::new("aaab AaAb");
    let matches = editor.find_all("aab", SENSITIVE);
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].range, TextRange::new(1, 4));
    let insensitive = editor.find_all("AaB", INSENSITIVE);
    assert_eq!(insensitive.len(), 2);
    assert_eq!(insensitive[0].range, TextRange::new(1, 4));
    assert_eq!(insensitive[1].range, TextRange::new(6, 9));

    assert_eq!(
        editor.find_next("a", 999, SENSITIVE_WRAP).unwrap().range,
        TextRange::new(0, 1)
    );
    assert_eq!(
        editor.find_previous("b", 0, SENSITIVE_WRAP).unwrap().range,
        TextRange::new(8, 9)
    );
    let unicode = Editor::new("éa");
    assert_eq!(
        unicode.find_next("a", 1, SENSITIVE).unwrap().range,
        TextRange::new(2, 3)
    );
}

#[test]
fn search_iterator_version_tracks_editor_version() {
    let mut editor = Editor::new("x");
    editor.set_mode(Mode::Insert);
    editor.set_cursor(1);
    editor.insert_text("abc");
    let matches: Vec<_> = editor.search_iter("abc", SENSITIVE).collect();
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].version, 1);
}

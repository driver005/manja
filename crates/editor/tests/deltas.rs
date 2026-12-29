use editor::{
    Command, CommandResult, EditDelta, EditDeltaError, Editor, LineEnding, Mode, Motion, TextRange,
};

/// Applies a sequence of deltas from `initial` and returns the reconstructed
/// text. Deltas sharing a version are applied right-to-left because their
/// offsets all refer to the document before that revision.
fn replay(initial: &str, deltas: &[EditDelta]) -> String {
    let mut text = initial.to_string();
    let mut index = 0;
    while index < deltas.len() {
        let version = deltas[index].version;
        let mut end = index + 1;
        while end < deltas.len() && deltas[end].version == version {
            end += 1;
        }
        let mut batch: Vec<&EditDelta> = deltas[index..end].iter().collect();
        batch.sort_by_key(|delta| std::cmp::Reverse(delta.start_byte));
        for delta in batch {
            assert!(delta.start_byte <= delta.old_end_byte);
            assert!(delta.old_end_byte <= text.len());
            assert!(delta.new_end_byte == delta.start_byte + delta.inserted_len());
            let inserted = delta.inserted_text();
            assert_eq!(inserted.len(), delta.inserted_len());
            text.replace_range(delta.start_byte..delta.old_end_byte, &inserted);
        }
        index = end;
    }
    text
}

fn capture(editor: &Editor, last: &mut u64, all: &mut Vec<EditDelta>, result: CommandResult) {
    let deltas = editor.edits_since(*last).unwrap();
    if result.changed {
        assert!(!deltas.is_empty(), "changed result must emit deltas");
        assert_eq!(deltas.last().unwrap().version, result.version);
    } else {
        assert!(deltas.is_empty(), "no-op result must not emit deltas");
        assert_eq!(*last, result.version);
    }
    assert!(editor.edits_since(result.version).unwrap().is_empty());
    *last = result.version;
    all.extend(deltas);
}

#[test]
fn deltas_cover_insert_delete_newline_tab_backspace_forward_delete_and_unicode() {
    let initial = "";
    let mut editor = Editor::new(initial);
    editor.set_mode(Mode::Insert);
    let mut last = 0;
    let mut all = Vec::new();

    let result = editor.insert_text("hé😀");
    capture(&editor, &mut last, &mut all, result);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].start_byte, 0);
    assert_eq!(all[0].old_end_byte, 0);
    assert_eq!(all[0].new_end_byte, "hé😀".len());
    assert_eq!(all[0].inserted_text(), "hé😀");
    assert!(all[0].is_insert());

    let result = editor.insert_newline();
    capture(&editor, &mut last, &mut all, result);

    let result = editor.insert_tab();
    capture(&editor, &mut last, &mut all, result);

    let result = editor.insert_text("x");
    capture(&editor, &mut last, &mut all, result);

    let result = editor.backspace();
    capture(&editor, &mut last, &mut all, result);
    assert_eq!(editor.text(), "hé😀\n\t");

    // Movement and selection changes are version-neutral and emit no deltas.
    let before = editor.version();
    let result = editor.set_cursor(0);
    assert!(!result.changed);
    assert_eq!(editor.version(), before);
    assert!(editor.edits_since(before).unwrap().is_empty());
    let result = editor.move_cursor(Motion::Right, 1, false);
    assert!(!result.changed);
    editor.set_cursor(0);

    let result = editor.delete_forward();
    capture(&editor, &mut last, &mut all, result);
    assert_eq!(editor.text(), "é😀\n\t");

    editor.set_cursor(0);
    let result = editor.insert_text("α\nβ");
    capture(&editor, &mut last, &mut all, result);
    assert_eq!(editor.text(), "α\nβé😀\n\t");

    // Backspace removes the preceding Unicode scalar/grapheme.
    editor.set_cursor("α\nβ".len());
    let result = editor.backspace();
    capture(&editor, &mut last, &mut all, result);
    assert_eq!(editor.text(), "α\né😀\n\t");

    assert_eq!(replay(initial, &all), editor.text());
    assert_eq!(last, editor.version());
}

#[test]
fn deltas_cover_commands_normalize_undo_redo_and_grouping() {
    let mut editor = Editor::new("x");
    editor.set_mode(Mode::Insert);
    editor.set_cursor(1);
    let mut last = 0;
    let mut all = Vec::new();

    let result = editor.insert_text("a");
    capture(&editor, &mut last, &mut all, result);
    let result = editor.insert_text("b");
    capture(&editor, &mut last, &mut all, result);
    editor.break_undo_group();
    let result = editor.insert_text("c");
    capture(&editor, &mut last, &mut all, result);
    assert_eq!(editor.text(), "xabc");

    let result = editor.undo();
    capture(&editor, &mut last, &mut all, result);
    assert_eq!(editor.text(), "xab");
    let result = editor.undo();
    capture(&editor, &mut last, &mut all, result);
    assert_eq!(editor.text(), "x");
    let result = editor.undo();
    capture(&editor, &mut last, &mut all, result);
    assert_eq!(editor.text(), "x");

    let result = editor.redo();
    capture(&editor, &mut last, &mut all, result);
    assert_eq!(editor.text(), "xab");
    let result = editor.redo();
    capture(&editor, &mut last, &mut all, result);
    assert_eq!(editor.text(), "xabc");
    let result = editor.redo();
    capture(&editor, &mut last, &mut all, result);
    assert_eq!(editor.text(), "xabc");

    assert_eq!(replay("x", &all), "xabc");

    let mut edited = Editor::new("one\ntwo");
    edited.set_cursor(4);
    let result = edited.execute(Command::DeleteLine);
    assert!(result.changed);
    assert_eq!(edited.text(), "one\n");
    let line_deltas = edited.edits_since(0).unwrap();
    assert_eq!(replay("one\ntwo", &line_deltas), edited.text());

    let mut join = Editor::new("one\ntwo");
    join.set_cursor(1);
    let result = join.execute(Command::JoinLines);
    assert!(result.changed);
    assert_eq!(join.text(), "one two");
    let join_deltas = join.edits_since(0).unwrap();
    assert_eq!(replay("one\ntwo", &join_deltas), join.text());

    let mut normalize = Editor::new("a\r\nb\r\n");
    normalize.set_line_ending(LineEnding::Lf);
    let result = normalize.execute(Command::NormalizeLineEndings);
    assert!(result.changed);
    assert_eq!(normalize.text(), "a\nb\n");
    let normalize_deltas = normalize.edits_since(0).unwrap();
    assert_eq!(normalize_deltas.len(), 2);
    assert!(
        normalize_deltas
            .windows(2)
            .all(|pair| pair[0].version == pair[1].version
                && pair[0].start_byte < pair[1].start_byte)
    );
    assert_eq!(replay("a\r\nb\r\n", &normalize_deltas), normalize.text());
    let version = normalize.version();
    let result = normalize.execute(Command::NormalizeLineEndings);
    assert!(!result.changed);
    assert_eq!(normalize.version(), version);
    assert!(normalize.edits_since(version).unwrap().is_empty());
}

#[test]
fn multi_hunk_revision_emits_ordered_deltas_with_one_version() {
    let mut editor = Editor::new("a\nb\nc");
    editor.set_mode(Mode::Insert);
    editor.select_all();
    let initial = editor.text();
    let result = editor.execute(Command::Indent);
    assert!(result.changed);
    assert_eq!(editor.text(), "    a\n    b\n    c");
    let deltas = editor.edits_since(0).unwrap();
    assert_eq!(deltas.len(), 3);
    assert!(deltas.iter().all(|delta| delta.version == 1));
    assert!(
        deltas
            .windows(2)
            .all(|pair| pair[0].start_byte < pair[1].start_byte)
    );
    assert!(deltas.iter().all(|delta| delta.is_insert()));
    assert_eq!(replay(&initial, &deltas), editor.text());
}

#[test]
fn no_op_changes_do_not_emit_deltas_or_advance_version() {
    let mut editor = Editor::new("abc");
    let result = editor.insert_text("");
    assert!(!result.changed);
    assert_eq!(editor.version(), 0);
    assert!(editor.edits_since(0).unwrap().is_empty());

    editor.set_mode(Mode::Insert);
    editor.set_cursor(0);
    let result = editor.backspace();
    assert!(!result.changed);
    assert_eq!(result.version, 0);
    assert_eq!(editor.text(), "abc");
    assert!(editor.edits_since(0).unwrap().is_empty());

    editor.set_cursor(3);
    let result = editor.delete_forward();
    assert!(!result.changed);
    assert_eq!(result.version, 0);
    assert_eq!(editor.text(), "abc");

    let result = editor.delete_selection();
    assert!(!result.changed);
    assert_eq!(result.version, 0);

    let result = editor.undo();
    assert!(!result.changed);
    assert_eq!(result.version, 0);

    let result = editor.redo();
    assert!(!result.changed);
    assert_eq!(result.version, 0);

    let mut unindented = Editor::new("abc");
    unindented.set_cursor(1);
    let result = unindented.execute(Command::Outdent);
    assert!(!result.changed);
    assert_eq!(unindented.version(), 0);
    assert_eq!(unindented.text(), "abc");
    assert!(unindented.edits_since(0).unwrap().is_empty());

    let mut normalized = Editor::new("a\nb\n");
    let result = normalized.execute(Command::NormalizeLineEndings);
    assert!(!result.changed);
    assert_eq!(normalized.version(), 0);
    assert!(normalized.edits_since(0).unwrap().is_empty());
}

#[test]
fn delta_history_reports_stale_and_future_versions_and_is_bounded() {
    let mut editor = Editor::new("abc");
    editor.set_mode(Mode::Insert);
    editor.set_cursor(3);
    let result = editor.insert_text("d");
    assert_eq!(result.version, 1);

    assert_eq!(
        editor.edits_since(2),
        Err(EditDeltaError::FutureVersion {
            requested: 2,
            current: 1
        })
    );
    assert!(editor.edits_since(1).unwrap().is_empty());
    assert_eq!(editor.edits_since(0).unwrap().len(), 1);

    editor.clear_edit_history();
    assert_eq!(
        editor.edits_since(0),
        Err(EditDeltaError::HistoryUnavailable {
            requested: 0,
            oldest_available: 1,
            current: 1
        })
    );
    assert!(editor.edits_since(1).unwrap().is_empty());
    // Clearing history does not change text, version, or undo behavior.
    assert_eq!(editor.text(), "abcd");
    assert_eq!(editor.version(), 1);

    let mut bounded = Editor::new("");
    bounded.set_mode(Mode::Insert);
    for _ in 0..600 {
        let result = bounded.insert_text("a");
        assert!(result.changed);
    }
    let current = bounded.version();
    assert_eq!(current, 600);
    assert!(matches!(
        bounded.edits_since(0),
        Err(EditDeltaError::HistoryUnavailable { .. })
    ));
    let recent = bounded.edits_since(current - 10).unwrap();
    assert_eq!(recent.len(), 10);
    assert_eq!(recent.first().unwrap().version, current - 9);
    assert_eq!(recent.last().unwrap().version, current);
}

#[test]
fn blockwise_selection_replacement_produces_multi_hunk_deltas() {
    let mut editor = Editor::new("abcd\nwxyz");
    editor.select_with_mode(1, 7, editor::VisualMode::Blockwise);
    assert_eq!(editor.selected_text(), "bcxy");
    let result = editor.replace_selection("Q");
    assert!(result.changed);
    assert_eq!(editor.text(), "aQd\nwQz");
    let deltas = editor.edits_since(0).unwrap();
    assert_eq!(deltas.len(), 2);
    assert_eq!(
        deltas
            .iter()
            .map(|delta| (delta.start_byte, delta.old_end_byte, delta.new_end_byte))
            .collect::<Vec<_>>(),
        vec![(1, 3, 2), (6, 8, 7)]
    );
    assert_eq!(replay("abcd\nwxyz", &deltas), editor.text());
}

#[test]
fn select_range_handles_multiline_and_unicode_ranges() {
    let mut editor = Editor::new("abc\ndef");
    editor.select_range(TextRange::new(0, 4));
    assert_eq!(editor.selection().ranges, vec![TextRange::new(0, 4)]);
    assert_eq!(editor.selected_text(), "abc\n");
    assert_eq!(editor.version(), 0);

    let mut unicode = Editor::new("é😀z");
    unicode.set_mode(Mode::Insert);
    unicode.select_range(TextRange::new(0, 6));
    assert_eq!(unicode.selection().ranges, vec![TextRange::new(0, 6)]);
    assert_eq!(unicode.selected_text(), "é😀");

    // Offsets inside a code point snap to the preceding boundary.
    unicode.select_range(TextRange::new(3, 3));
    assert!(unicode.selection().ranges.is_empty());
    assert_eq!(unicode.cursor_offset(), 2);
}

#[test]
fn newest_revision_exceeding_delta_budget_is_kept_complete() {
    let initial = "a\n".repeat(520);
    let mut editor = Editor::new(&initial);
    editor.set_mode(Mode::Insert);
    editor.select_all();
    let result = editor.execute(Command::Indent);
    assert!(result.changed);
    let deltas = editor.edits_since(0).unwrap();
    assert!(deltas.len() > 512);
    assert!(deltas.iter().all(|delta| delta.version == 1));
    assert_eq!(replay(&initial, &deltas), editor.text());

    let result = editor.insert_text("x");
    assert!(result.changed);
    assert_eq!(editor.version(), 2);
    assert!(matches!(
        editor.edits_since(0),
        Err(EditDeltaError::HistoryUnavailable { .. })
    ));
    let recent = editor.edits_since(1).unwrap();
    assert_eq!(recent.len(), 1);
    assert_eq!(recent[0].version, 2);
}

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use editor::{
    Command, Editor, EditorError, LineEnding, Mode, Motion, TextPosition, TextRange, Viewport,
    VisualMode,
};

static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> Self {
        let id = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "editor-test-{}-{}-{}",
            std::process::id(),
            id,
            label
        ));
        fs::create_dir_all(&path).unwrap();
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }

    fn file(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn insert_editor(text: &str) -> Editor {
    let mut editor = Editor::new(text);
    editor.set_mode(Mode::Insert);
    editor
}

#[test]
fn open_and_save_roundtrip_through_tempfiles() {
    let dir = TempDir::new("roundtrip");
    let file = dir.file("doc.txt");
    fs::write(&file, "hello\nworld\n").unwrap();

    let mut editor = Editor::open_file(&file).unwrap();
    assert_eq!(editor.text(), "hello\nworld\n");
    assert_eq!(editor.path(), Some(file.as_path()));
    assert!(!editor.is_dirty());
    let id = editor.id();
    assert_eq!(editor.id(), id);

    editor.set_mode(Mode::Insert);
    editor.move_cursor(Motion::DocumentEnd, 1, false);
    editor.insert_text("!");
    assert!(editor.is_dirty());
    assert_eq!(editor.text(), "hello\nworld\n!");
    assert_eq!(editor.version(), 1);

    editor.save().unwrap();
    assert!(!editor.is_dirty());
    assert_eq!(editor.version(), 1);
    assert_eq!(fs::read_to_string(&file).unwrap(), "hello\nworld\n!");

    let other = dir.file("other.txt");
    editor.save_to(&other).unwrap();
    assert_eq!(editor.path(), Some(other.as_path()));
    assert_eq!(fs::read_to_string(&other).unwrap(), "hello\nworld\n!");

    let reopened = Editor::open_file(&other).unwrap();
    assert_eq!(reopened.text(), editor.text());
    assert_eq!(reopened.version(), 0);
    assert_ne!(reopened.id(), id);
}

#[test]
fn file_errors_are_explicit() {
    let dir = TempDir::new("errors");
    let missing = dir.file("missing.txt");
    match Editor::open_file(&missing) {
        Err(EditorError::ReadFile { path, .. }) => assert_eq!(path, missing),
        other => panic!("expected ReadFile, got {other:?}"),
    }

    let mut editor = Editor::new("x");
    match editor.save() {
        Err(EditorError::NoPath) => {}
        other => panic!("expected NoPath, got {other:?}"),
    }

    let bad_dest = dir.path().join("no-such-dir").join("out.txt");
    match editor.save_to(&bad_dest) {
        Err(EditorError::WriteFile { path, .. }) => assert_eq!(path, bad_dest),
        other => panic!("expected WriteFile, got {other:?}"),
    }
    assert_eq!(editor.path(), None);

    let invalid_utf8 = dir.file("invalid.txt");
    fs::write(&invalid_utf8, [0xff, 0xfe]).unwrap();
    match Editor::open_file(&invalid_utf8) {
        Err(EditorError::ReadFile { .. }) => {}
        other => panic!("expected ReadFile for invalid UTF-8, got {other:?}"),
    }
}

#[test]
fn insert_newline_tab_backspace_and_delete() {
    let mut editor = insert_editor("");
    let result = editor.insert_text("abc");
    assert!(result.changed);
    assert_eq!(result.mode, Mode::Insert);
    assert_eq!(result.version, 1);
    assert_eq!(editor.text(), "abc");

    editor.insert_newline();
    assert_eq!(editor.text(), "abc\n");
    editor.insert_text("def");
    assert_eq!(editor.text(), "abc\ndef");
    editor.backspace();
    assert_eq!(editor.text(), "abc\nde");

    editor.insert_tab();
    assert_eq!(editor.text(), "abc\nde\t");
    editor.move_cursor(Motion::Left, 1, false);
    let result = editor.delete_forward();
    assert!(result.changed);
    assert_eq!(editor.text(), "abc\nde");

    let mut indented = insert_editor("  abc");
    indented.move_cursor(Motion::LineEnd, 1, false);
    indented.insert_newline();
    assert_eq!(indented.text(), "  abc\n  ");
}

#[test]
fn typing_replaces_visual_selection_and_delete_selection_clears_it() {
    let mut editor = Editor::new("hello world");
    editor.select(0, 4);
    assert_eq!(editor.selection().ranges, vec![TextRange::new(0, 5)]);
    editor.insert_text("bye");
    assert_eq!(editor.text(), "bye world");
    assert_eq!(editor.mode(), Mode::Insert);
    assert_eq!(editor.cursor_offset(), 3);

    let mut editor = Editor::new("hello world");
    editor.select(0, 4);
    let result = editor.delete_selection();
    assert!(result.changed);
    assert_eq!(editor.text(), " world");
    assert_eq!(editor.mode(), Mode::Normal);
    assert_eq!(editor.cursor_offset(), 0);
}

#[test]
fn unicode_graphemes_are_moved_and_deleted_as_units() {
    let mut editor = Editor::new("e\u{301}😀z");
    assert_eq!(editor.text().len(), 8);
    editor.set_mode(Mode::Insert);
    editor.set_cursor(3);
    assert_eq!(editor.cursor_offset(), 3);

    editor.move_cursor(Motion::Left, 1, false);
    assert_eq!(editor.cursor_offset(), 0);
    editor.move_cursor(Motion::Right, 1, false);
    assert_eq!(editor.cursor_offset(), 3);

    editor.delete_forward();
    assert_eq!(editor.text(), "e\u{301}z");
    assert_eq!(editor.cursor_offset(), 3);
    editor.backspace();
    assert_eq!(editor.text(), "z");
    assert_eq!(editor.cursor_offset(), 0);

    let mut editor = insert_editor("");
    editor.insert_text("a😀b");
    editor.set_cursor(5);
    editor.backspace();
    assert_eq!(editor.text(), "ab");
    assert_eq!(editor.cursor_offset(), 1);

    let mut editor = insert_editor("é😀");
    editor.set_cursor(1);
    assert_eq!(editor.cursor_offset(), 0);
    editor.set_cursor(100);
    assert_eq!(editor.cursor_offset(), 6);
    assert_eq!(
        editor.offset_to_position(2),
        TextPosition {
            line: 0,
            byte_column: 2
        }
    );
    assert_eq!(
        editor.position_to_offset(TextPosition {
            line: 0,
            byte_column: 2
        }),
        2
    );
    assert_eq!(
        editor.position_to_offset(TextPosition {
            line: 0,
            byte_column: 3
        }),
        2
    );
}

#[test]
fn cursor_movement_primitives() {
    let mut editor = Editor::new("one two\nthree four\nlast");
    assert_eq!(editor.mode(), Mode::Normal);
    assert_eq!(editor.cursor_offset(), 0);

    editor.move_cursor(Motion::Right, 1, false);
    assert_eq!(editor.cursor_offset(), 1);
    editor.move_cursor(Motion::Left, 1, false);
    assert_eq!(editor.cursor_offset(), 0);
    editor.move_cursor(Motion::WordForward, 1, false);
    assert_eq!(editor.cursor_offset(), 4);
    editor.move_cursor(Motion::LineEnd, 1, false);
    assert_eq!(editor.cursor_offset(), 6);
    editor.move_cursor(Motion::DocumentStart, 1, false);
    assert_eq!(editor.cursor_offset(), 0);
    editor.move_cursor(Motion::DocumentEnd, 1, false);
    assert_eq!(editor.cursor_offset(), 22);

    editor.set_cursor(2);
    editor.move_cursor(Motion::Down, 1, false);
    assert_eq!(editor.cursor_offset(), 10);
    editor.move_cursor(Motion::Down, 1, false);
    assert_eq!(editor.cursor_offset(), 21);
    editor.move_cursor(Motion::Up, 1, false);
    assert_eq!(editor.cursor_offset(), 10);
    editor.move_cursor(Motion::Up, 1, false);
    assert_eq!(editor.cursor_offset(), 2);

    let mut wrapped = Editor::new("abcdef\nxy\nabcdef");
    wrapped.set_cursor(4);
    wrapped.move_cursor(Motion::Down, 1, false);
    assert_eq!(wrapped.cursor_offset(), 8);
    wrapped.move_cursor(Motion::Down, 1, false);
    assert_eq!(wrapped.cursor_offset(), 14);

    let mut lines = Editor::new("  hello\nworld");
    lines.set_cursor(3);
    lines.move_cursor(Motion::FirstNonBlank, 1, false);
    assert_eq!(lines.cursor_offset(), 2);
    lines.move_cursor(Motion::LineStart, 1, false);
    assert_eq!(lines.cursor_offset(), 0);
    lines.move_cursor(Motion::LineEnd, 1, false);
    assert_eq!(lines.cursor_offset(), 6);
    lines.move_cursor(Motion::DocumentEnd, 1, false);
    assert_eq!(lines.cursor_offset(), 12);
    lines.move_cursor(Motion::DocumentStart, 1, false);
    assert_eq!(lines.cursor_offset(), 0);

    let mut pairs = Editor::new("fn (a) { b }");
    pairs.set_cursor(3);
    assert_eq!(&pairs.text()[3..4], "(");
    pairs.move_cursor(Motion::MatchPair, 1, false);
    assert_eq!(pairs.cursor_offset(), 5);

    let mut words = Editor::new("alpha beta gamma");
    words.set_cursor(0);
    words.move_cursor(Motion::WordForward, 2, false);
    assert_eq!(words.cursor_offset(), 11);
    words.move_cursor(Motion::WordBackward, 1, false);
    assert_eq!(words.cursor_offset(), 6);
}

#[test]
fn selection_info_for_visual_modes_and_insert_mode() {
    let mut editor = Editor::new("one two\nthree");
    let info = editor.selection();
    assert_eq!(info.mode, Mode::Normal);
    assert_eq!(info.cursor, 0);
    assert_eq!(info.anchor, None);
    assert!(info.ranges.is_empty());
    assert_eq!(info.carets, vec![0]);
    assert!(!info.has_selection());

    let result = editor.select(0, 2);
    assert!(!result.changed);
    assert_eq!(result.mode, Mode::Visual(VisualMode::Character));
    let info = editor.selection();
    assert_eq!(info.mode, Mode::Visual(VisualMode::Character));
    assert_eq!(info.cursor, 2);
    assert_eq!(info.anchor, Some(0));
    assert_eq!(info.ranges, vec![TextRange::new(0, 3)]);
    assert_eq!(info.carets, vec![2]);
    assert!(info.has_selection());

    editor.select(6, 2);
    let info = editor.selection();
    assert_eq!(info.anchor, Some(6));
    assert_eq!(info.cursor, 2);
    assert_eq!(info.ranges, vec![TextRange::new(2, 7)]);

    editor.select_with_mode(0, 2, VisualMode::Linewise);
    let info = editor.selection();
    assert_eq!(info.mode, Mode::Visual(VisualMode::Linewise));
    assert_eq!(info.ranges, vec![TextRange::new(0, 8)]);

    editor.set_cursor(4);
    assert_eq!(editor.mode(), Mode::Normal);
    assert_eq!(editor.cursor_offset(), 4);
    assert!(editor.selection().ranges.is_empty());

    editor.select_all();
    assert_eq!(editor.mode(), Mode::Visual(VisualMode::Character));
    let info = editor.selection();
    assert_eq!(info.ranges, vec![TextRange::new(0, 13)]);
    assert_eq!(info.cursor, 12);

    let mut block = Editor::new("abcd\nwxyz");
    block.select_with_mode(1, 7, VisualMode::Blockwise);
    let info = block.selection();
    assert_eq!(info.mode, Mode::Visual(VisualMode::Blockwise));
    assert_eq!(
        info.ranges,
        vec![TextRange::new(1, 3), TextRange::new(6, 8)]
    );

    let mut insert = insert_editor("abcdef");
    insert.select_all();
    assert_eq!(insert.mode(), Mode::Insert);
    let info = insert.selection();
    assert_eq!(info.ranges, vec![TextRange::new(0, 6)]);
    assert_eq!(info.cursor, 6);
}

#[test]
fn mode_switching_semantics() {
    let mut editor = Editor::new("abc\ndef");
    let version = editor.version();
    let result = editor.set_mode(Mode::Insert);
    assert!(!result.changed);
    assert_eq!(result.version, version);
    assert_eq!(editor.mode(), Mode::Insert);

    editor.move_cursor(Motion::DocumentEnd, 1, false);
    assert_eq!(editor.cursor_offset(), 7);
    editor.set_mode(Mode::Normal);
    assert_eq!(editor.mode(), Mode::Normal);
    assert_eq!(editor.cursor_offset(), 6);

    editor.set_mode(Mode::Visual(VisualMode::Linewise));
    assert_eq!(editor.mode(), Mode::Visual(VisualMode::Linewise));
    editor.set_mode(Mode::Visual(VisualMode::Blockwise));
    assert_eq!(editor.mode(), Mode::Visual(VisualMode::Blockwise));

    editor.execute(Command::EnterMode(Mode::Normal));
    assert_eq!(editor.mode(), Mode::Normal);

    let version = editor.version();
    editor.execute(Command::EnterMode(Mode::Insert));
    assert_eq!(editor.mode(), Mode::Insert);
    assert_eq!(editor.version(), version);
}

#[test]
fn undo_redo_groups_and_versions() {
    let mut editor = Editor::new("x");
    assert_eq!(editor.version(), 0);
    editor.set_mode(Mode::Insert);
    editor.move_cursor(Motion::DocumentEnd, 1, false);
    assert_eq!(editor.version(), 0);

    editor.insert_text("a");
    assert_eq!(editor.version(), 1);
    editor.insert_text("b");
    assert_eq!(editor.version(), 2);
    assert_eq!(editor.text(), "xab");

    editor.move_cursor(Motion::Left, 1, false);
    editor.insert_text("c");
    assert_eq!(editor.version(), 3);
    assert_eq!(editor.text(), "xacb");

    let undo = editor.undo();
    assert!(undo.changed);
    assert_eq!(undo.version, 4);
    assert_eq!(editor.text(), "xab");
    let undo = editor.undo();
    assert!(undo.changed);
    assert_eq!(undo.version, 5);
    assert_eq!(editor.text(), "x");
    let undo = editor.undo();
    assert!(!undo.changed);
    assert_eq!(undo.version, 5);

    let redo = editor.redo();
    assert!(redo.changed);
    assert_eq!(redo.version, 6);
    assert_eq!(editor.text(), "xab");
    let redo = editor.redo();
    assert!(redo.changed);
    assert_eq!(redo.version, 7);
    assert_eq!(editor.text(), "xacb");
    let redo = editor.redo();
    assert!(!redo.changed);
    assert_eq!(redo.version, 7);

    let mut explicit = insert_editor("");
    explicit.insert_text("a");
    explicit.break_undo_group();
    explicit.insert_text("b");
    assert_eq!(explicit.text(), "ab");
    explicit.undo();
    assert_eq!(explicit.text(), "a");
    explicit.undo();
    assert_eq!(explicit.text(), "");
    explicit.redo();
    assert_eq!(explicit.text(), "a");
    explicit.redo();
    assert_eq!(explicit.text(), "ab");

    let mut newlines = insert_editor("");
    newlines.insert_text("a");
    newlines.insert_newline();
    newlines.insert_text("b");
    assert_eq!(newlines.text(), "a\nb");
    newlines.undo();
    assert_eq!(newlines.text(), "a\n");
    newlines.undo();
    assert_eq!(newlines.text(), "a");
    newlines.undo();
    assert_eq!(newlines.text(), "");
}

#[test]
fn version_and_snapshot_handoff_for_syntax() {
    let mut editor = Editor::new("alpha");
    assert_eq!(editor.version(), 0);
    let snapshot0 = editor.snapshot();
    assert_eq!(snapshot0.version(), 0);
    assert_eq!(snapshot0.rope().to_string(), "alpha");
    assert_eq!(snapshot0.len(), 5);
    assert!(!snapshot0.is_empty());

    editor.set_mode(Mode::Insert);
    editor.set_cursor(5);
    assert_eq!(editor.version(), 0);
    editor.select(0, 2);
    assert_eq!(editor.version(), 0);
    editor.insert_text("X");
    assert_eq!(editor.text(), "Xha");
    assert_eq!(editor.version(), 1);

    let snapshot1 = editor.snapshot();
    assert_eq!(snapshot1.version(), 1);
    assert_eq!(snapshot1.rope().to_string(), "Xha");
    assert_eq!(snapshot1.rope().len(), 3);
    assert_eq!(snapshot0.version(), 0);
    assert_eq!(snapshot0.rope().to_string(), "alpha");
    assert_eq!(editor.rope().to_string(), "Xha");
    let cloned = snapshot1.clone();
    assert_eq!(cloned.version(), 1);
    assert_eq!(cloned.rope().to_string(), "Xha");
    assert_eq!(cloned.into_rope().to_string(), "Xha");

    editor.undo();
    assert_eq!(editor.version(), 2);
    assert_eq!(editor.text(), "alpha");
    assert_eq!(editor.snapshot().rope().to_string(), "alpha");
}

#[test]
fn display_lines_and_viewports() {
    let mut editor = Editor::new("one\n\nthree\r\nfour");
    assert_eq!(editor.line_count(), 4);

    let line0 = editor.line(0).unwrap();
    assert_eq!(line0.line, 0);
    assert_eq!(line0.text, "one");
    assert_eq!(line0.as_str(), "one");
    assert_eq!(line0.range, TextRange::new(0, 3));
    assert_eq!(line0.full_range, TextRange::new(0, 4));
    assert!(line0.has_line_ending);

    let line1 = editor.line(1).unwrap();
    assert_eq!(line1.text, "");
    assert_eq!(line1.range, TextRange::new(4, 4));
    assert_eq!(line1.full_range, TextRange::new(4, 5));
    assert!(line1.has_line_ending);

    let line2 = editor.line(2).unwrap();
    assert_eq!(line2.text, "three");
    assert_eq!(line2.range, TextRange::new(5, 10));
    assert_eq!(line2.full_range, TextRange::new(5, 12));
    assert!(line2.has_line_ending);

    let line3 = editor.line(3).unwrap();
    assert_eq!(line3.text, "four");
    assert_eq!(line3.range, TextRange::new(12, 16));
    assert_eq!(line3.full_range, TextRange::new(12, 16));
    assert!(!line3.has_line_ending);
    assert!(editor.line(4).is_none());

    let visible = editor.visible_lines(Viewport::new(1, 2));
    assert_eq!(
        visible.iter().map(|line| line.line).collect::<Vec<_>>(),
        vec![1, 2]
    );
    assert_eq!(visible[1].text, "three");
    assert!(editor.visible_lines(Viewport::new(4, 2)).is_empty());
    assert!(editor.visible_lines(Viewport::new(99, 2)).is_empty());
    let tail = editor.visible_lines(Viewport::new(2, 100));
    assert_eq!(tail.len(), 2);
    assert_eq!(tail[0].line, 2);
    assert_eq!(tail[1].line, 3);

    assert_eq!(editor.text_in_range(TextRange::new(0, 3)), "one");
    assert_eq!(editor.text_in_range(TextRange::new(7, 5)), "th");
    assert_eq!(
        editor.text_in_range(TextRange::new(0, 999)),
        "one\n\nthree\r\nfour"
    );

    editor.set_cursor(10);
    assert_eq!(
        editor.cursor_position(),
        TextPosition {
            line: 2,
            byte_column: 4
        }
    );
    assert_eq!(
        editor.offset_to_position(10),
        TextPosition {
            line: 2,
            byte_column: 5
        }
    );
    assert_eq!(
        editor.position_to_offset(TextPosition {
            line: 99,
            byte_column: 99
        }),
        16
    );

    let empty = Editor::new("");
    assert_eq!(empty.line_count(), 1);
    let only = empty.line(0).unwrap();
    assert_eq!(only.text, "");
    assert_eq!(only.range, TextRange::caret(0));
    assert!(!only.has_line_ending);
    assert!(empty.line(1).is_none());
}

#[test]
fn crlf_line_endings_are_preserved_and_normalized() {
    let mut editor = insert_editor("a\r\nb\r\n");
    assert_eq!(editor.line_ending(), LineEnding::CrLf);
    assert_eq!(editor.line_ending().to_string(), "\r\n");
    assert_eq!(editor.line_ending().byte_len(), 2);
    assert_eq!(editor.text(), "a\r\nb\r\n");
    assert_eq!(editor.line(0).unwrap().text, "a");

    editor.move_cursor(Motion::DocumentEnd, 1, false);
    editor.insert_newline();
    assert_eq!(editor.text(), "a\r\nb\r\n\r\n");

    editor.move_cursor(Motion::DocumentStart, 1, false);
    editor.set_line_ending(LineEnding::Lf);
    editor.insert_newline();
    assert_eq!(editor.text(), "\na\r\nb\r\n\r\n");

    let mut normalize = insert_editor("a\r\nb\n");
    normalize.set_line_ending(LineEnding::Lf);
    let result = normalize.execute(Command::NormalizeLineEndings);
    assert!(result.changed);
    assert_eq!(normalize.text(), "a\nb\n");

    let mut no_change = Editor::new("a\nb\n");
    let result = no_change.execute(Command::NormalizeLineEndings);
    assert!(!result.changed);
    assert_eq!(result.version, 0);
}

#[test]
fn command_dispatch_covers_line_and_selection_edits() {
    let mut editor = Editor::new("one\ntwo\nthree");
    editor.set_cursor(4);
    let result = editor.execute(Command::DeleteLine);
    assert!(result.changed);
    assert_eq!(editor.text(), "one\nthree");

    let mut join = Editor::new("one\ntwo");
    join.set_cursor(1);
    let result = join.execute(Command::JoinLines);
    assert!(result.changed);
    assert_eq!(join.text(), "one two");

    let mut indent = Editor::new("abc");
    indent.set_cursor(0);
    let result = indent.execute(Command::Indent);
    assert!(result.changed);
    assert_eq!(indent.text(), "    abc");

    let mut outdent = Editor::new("    abc");
    outdent.set_cursor(4);
    let result = outdent.execute(Command::Outdent);
    assert!(result.changed);
    assert_eq!(outdent.text(), "abc");

    let mut duplicate = insert_editor("one\ntwo");
    duplicate.set_cursor(0);
    let result = duplicate.execute(Command::DuplicateLineDown);
    assert!(result.changed);
    assert_eq!(duplicate.text(), "one\none\ntwo");

    let mut moved = insert_editor("one\ntwo");
    moved.set_cursor(0);
    let result = moved.execute(Command::MoveLineDown);
    assert!(result.changed);
    assert_eq!(moved.text(), "two\none");

    let mut insert = insert_editor("alpha beta");
    insert.set_cursor(0);
    insert.execute(Command::DeleteWordForward);
    assert_eq!(insert.text(), "beta");
}

#[test]
fn extend_selection_in_normal_and_insert_modes() {
    let mut editor = Editor::new("abcdef");
    editor.move_cursor(Motion::Right, 2, true);
    assert_eq!(editor.mode(), Mode::Visual(VisualMode::Character));
    assert_eq!(editor.cursor_offset(), 2);
    assert_eq!(editor.selection().anchor, Some(0));
    assert_eq!(editor.selection().ranges, vec![TextRange::new(0, 3)]);

    editor.move_cursor(Motion::Right, 1, false);
    assert_eq!(editor.cursor_offset(), 3);
    assert_eq!(editor.selection().ranges, vec![TextRange::new(0, 4)]);

    let mut insert = insert_editor("abcdef");
    insert.move_cursor(Motion::Right, 2, true);
    assert_eq!(insert.mode(), Mode::Insert);
    assert_eq!(insert.cursor_offset(), 2);
    assert_eq!(insert.selection().ranges, vec![TextRange::new(0, 2)]);
    assert_eq!(insert.selection().carets, vec![2]);
    insert.move_cursor(Motion::Right, 1, true);
    assert_eq!(insert.cursor_offset(), 3);
    assert_eq!(insert.selection().ranges, vec![TextRange::new(0, 3)]);
    insert.move_cursor(Motion::Right, 1, false);
    assert_eq!(insert.cursor_offset(), 4);
    assert!(insert.selection().ranges.is_empty());
}

#[test]
fn debug_format_includes_core_editor_state() {
    let mut editor = Editor::new("abc");
    editor.set_mode(Mode::Insert);
    editor.set_cursor(1);
    editor.insert_text("x");
    let debug = format!("{editor:?}");
    assert!(debug.contains("Editor"));
    assert!(debug.contains("version: 1"));
    assert!(debug.contains("mode: Insert"));
    assert!(debug.contains("cursor: 2"));
    assert!(debug.contains("dirty: true"));
}

#[test]
fn motions_cover_word_end_paragraph_and_zero_count() {
    let mut editor = Editor::new("one two\n\nthree four");
    editor.set_cursor(0);
    editor.move_cursor(Motion::WordEndForward, 1, false);
    assert_eq!(editor.cursor_offset(), 2);
    editor.set_cursor(0);
    editor.move_cursor(Motion::Right, 0, false);
    assert_eq!(editor.cursor_offset(), 1);

    let start = editor.cursor_offset();
    editor.move_cursor(Motion::ParagraphForward, 1, false);
    assert!(editor.cursor_offset() > start);
    let after_forward = editor.cursor_offset();
    editor.move_cursor(Motion::ParagraphBackward, 1, false);
    assert!(editor.cursor_offset() < after_forward);
}

#[test]
fn mode_switches_and_selection_replacement_edge_cases() {
    let mut editor = Editor::new("abc");
    editor.select_with_mode(0, 1, VisualMode::Character);
    assert_eq!(editor.selection().ranges, vec![TextRange::new(0, 2)]);
    editor.set_mode(Mode::Insert);
    assert_eq!(editor.mode(), Mode::Insert);
    assert!(editor.selection().ranges.is_empty());

    let mut no_selection = Editor::new("abc");
    let version = no_selection.version();
    let result = no_selection.replace_selection("");
    assert!(!result.changed);
    assert_eq!(result.version, version);
    assert_eq!(no_selection.text(), "abc");

    let mut selected = Editor::new("abc");
    selected.select_range(TextRange::new(0, 2));
    let result = selected.replace_selection("");
    assert!(result.changed);
    assert_eq!(selected.text(), "c");
    assert_eq!(selected.mode(), Mode::Normal);
}

#[test]
fn command_dispatch_covers_remaining_line_and_word_edits() {
    let mut delete_backward = insert_editor("alpha beta");
    delete_backward.set_cursor(10);
    let result = delete_backward.execute(Command::DeleteWordBackward);
    assert!(result.changed);
    assert_eq!(delete_backward.text(), "alpha ");

    let mut moved_up = insert_editor("one\ntwo");
    moved_up.set_cursor(4);
    let result = moved_up.execute(Command::MoveLineUp);
    assert!(result.changed);
    assert_eq!(moved_up.text(), "two\none");

    let mut duplicate_up = insert_editor("one\ntwo");
    duplicate_up.set_cursor(0);
    let result = duplicate_up.execute(Command::DuplicateLineUp);
    assert!(result.changed);
    assert_eq!(duplicate_up.text(), "one\none\ntwo");
}

#[test]
fn range_and_visible_line_edge_cases() {
    let editor = Editor::new("é😀\nabc");
    assert_eq!(editor.text_in_range(TextRange::new(1, 3)), "é");
    assert_eq!(editor.text_in_range(TextRange::new(99, 100)), "");
    assert!(editor.visible_lines(Viewport::new(0, 0)).is_empty());
    assert_eq!(
        editor.offset_to_position(999),
        TextPosition {
            line: 1,
            byte_column: 3
        }
    );

    let mut normal = Editor::new("abc\ndef");
    normal.select_range(TextRange::new(1, 1));
    assert_eq!(normal.mode(), Mode::Normal);
    assert_eq!(normal.cursor_offset(), 1);
    assert!(normal.selection().ranges.is_empty());
}

#[test]
fn save_preserves_crlf_line_endings_byte_for_byte() {
    let dir = TempDir::new("crlf-save");
    let file = dir.file("crlf.txt");
    fs::write(&file, "one\r\ntwo\r\n").unwrap();
    let mut editor = Editor::open_file(&file).unwrap();
    editor.set_mode(Mode::Insert);
    editor.move_cursor(Motion::DocumentEnd, 1, false);
    editor.insert_text("three");
    editor.save().unwrap();
    assert_eq!(fs::read(&file).unwrap(), b"one\r\ntwo\r\nthree");
}

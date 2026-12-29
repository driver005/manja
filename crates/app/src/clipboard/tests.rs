use super::*;
use editor::{Mode, VisualMode};

#[derive(Default)]
struct FakeClipboard {
    text: Option<String>,
    unavailable: bool,
    fail_write: bool,
    writes: usize,
}

impl ClipboardBackend for FakeClipboard {
    fn read_text(&mut self) -> Result<Option<String>, ClipboardError> {
        if self.unavailable {
            Err(ClipboardError::Unavailable)
        } else {
            Ok(self.text.clone())
        }
    }

    fn write_text(&mut self, text: &str) -> Result<(), ClipboardError> {
        if self.fail_write {
            return Err(ClipboardError::Failed(String::from("backend failure")));
        }
        self.writes += 1;
        self.text = Some(text.to_owned());
        Ok(())
    }
}

#[test]
fn copy_visual_selection_uses_exact_selection_range() {
    let mut editor = Editor::new("one two three\nfour");
    editor.select_with_mode(4, 6, VisualMode::Character); // "two"
    let mut clipboard = FakeClipboard::default();
    let report = copy(&editor, &mut clipboard).expect("copy selection");
    assert_eq!(clipboard.text.as_deref(), Some("two"));
    assert_eq!(report.chars, 3);
    assert!(!report.normal_line);

    // Multi-line visual selection copies the exact range, not whole doc.
    editor.select_with_mode(8, 17, VisualMode::Character);
    let mut clipboard = FakeClipboard::default();
    let report = copy(&editor, &mut clipboard).expect("copy multi-line");
    assert_eq!(clipboard.text.as_deref(), Some("three\nfour"));
    assert_eq!(report.chars, 10);
}

#[test]
fn copy_normal_mode_copies_current_line_including_line_ending() {
    let mut editor = Editor::new("alpha\nbeta\n");
    editor.move_cursor(editor::Motion::Down, 1, false);
    let mut clipboard = FakeClipboard::default();
    let report = copy(&editor, &mut clipboard).expect("copy current line");
    assert_eq!(clipboard.text.as_deref(), Some("beta\n"));
    assert!(report.normal_line);
}

#[test]
fn copy_without_selection_skips_in_insert_and_visual_modes() {
    let mut editor = Editor::new("abc");
    editor.set_mode(Mode::Insert);
    let mut clipboard = FakeClipboard::default();
    assert_eq!(
        copy(&editor, &mut clipboard),
        Err(ClipboardFailure::NoSelection)
    );
    assert_eq!(clipboard.writes, 0);

    let mut empty_visual = Editor::new("");
    empty_visual.set_mode(Mode::Visual(VisualMode::Character));
    assert_eq!(
        copy(&empty_visual, &mut clipboard),
        Err(ClipboardFailure::NoSelection)
    );
    assert_eq!(clipboard.writes, 0);
}

#[test]
fn copy_reports_clipboard_failure() {
    let editor = Editor::new("line\n");
    let mut clipboard = FakeClipboard {
        fail_write: true,
        ..Default::default()
    };
    assert_eq!(
        copy(&editor, &mut clipboard),
        Err(ClipboardFailure::Failed(String::from("backend failure")))
    );
}

#[test]
fn cut_copies_and_deletes_through_delete_selection() {
    let mut editor = Editor::new("one two three");
    editor.select_with_mode(4, 6, VisualMode::Character); // "two"
    let mut clipboard = FakeClipboard::default();
    let chars = cut(&mut editor, &mut clipboard).expect("cut selection");
    assert_eq!(chars, 3);
    assert_eq!(clipboard.text.as_deref(), Some("two"));
    assert_eq!(editor.text(), "one  three");
    assert_eq!(editor.mode(), Mode::Normal);
}

#[test]
fn cut_without_selection_or_failed_clipboard_leaves_document_unchanged() {
    let mut editor = Editor::new("unchanged");
    let mut clipboard = FakeClipboard::default();
    assert_eq!(
        cut(&mut editor, &mut clipboard),
        Err(ClipboardFailure::NoSelection)
    );
    assert_eq!(editor.text(), "unchanged");
    assert_eq!(clipboard.writes, 0);

    editor.select_with_mode(0, 3, VisualMode::Character);
    let mut failing = FakeClipboard {
        fail_write: true,
        ..Default::default()
    };
    assert_eq!(
        cut(&mut editor, &mut failing),
        Err(ClipboardFailure::Failed(String::from("backend failure")))
    );
    assert_eq!(editor.text(), "unchanged");
}

#[test]
fn paste_normalizes_line_endings_and_reports_missing_text() {
    let mut editor = Editor::new("");
    editor.set_mode(Mode::Insert);
    let mut clipboard = FakeClipboard {
        text: Some(String::from("a\r\nb\rc")),
        ..Default::default()
    };
    let chars = paste(&mut editor, &mut clipboard).expect("paste");
    assert_eq!(chars, 6);
    assert_eq!(editor.text(), "a\nb\nc");

    let mut empty = FakeClipboard::default();
    assert_eq!(
        paste(&mut editor, &mut empty),
        Err(ClipboardFailure::NoText)
    );
    let mut unavailable = FakeClipboard {
        unavailable: true,
        ..Default::default()
    };
    assert_eq!(
        paste(&mut editor, &mut unavailable),
        Err(ClipboardFailure::Unavailable)
    );
    assert_eq!(editor.text(), "a\nb\nc");
}

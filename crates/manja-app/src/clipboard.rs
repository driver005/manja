//! Clipboard helpers with a small backend trait for testable copy/cut/paste.
//!
//! The app supplies a GPUI clipboard adapter; unit tests use an in-memory fake.
//! Selection copies read exact ranges through `Editor::text_in_range` rather
//! than copying the whole document.

use manja_editor::{Command, Editor};

/// Failure reported by a clipboard backend.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ClipboardError {
    /// No clipboard backend/item is available.
    Unavailable,
    /// The platform clipboard operation failed.
    #[allow(dead_code)] // GPUI's clipboard API is infallible today; kept for future backends.
    Failed(String),
}

/// Minimal clipboard operations needed by copy, cut, and paste.
pub trait ClipboardBackend {
    /// Reads clipboard text.
    ///
    /// `Ok(None)` means a clipboard exists but contains no text item.
    fn read_text(&mut self) -> Result<Option<String>, ClipboardError>;

    /// Writes text to the clipboard.
    fn write_text(&mut self, text: &str) -> Result<(), ClipboardError>;
}

/// User-facing failure category for copy, cut, and paste.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ClipboardFailure {
    /// Nothing is selected (or no copyable line text exists).
    NoSelection,
    /// Clipboard is unavailable.
    Unavailable,
    /// Clipboard contains no text.
    NoText,
    /// Backend reported an I/O or platform error.
    Failed(String),
}

impl ClipboardFailure {
    fn from_error(error: ClipboardError) -> Self {
        match error {
            ClipboardError::Unavailable => Self::Unavailable,
            ClipboardError::Failed(message) => Self::Failed(message),
        }
    }
}

/// Details of a successful copy operation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CopyReport {
    /// Number of copied characters.
    pub chars: usize,
    /// `true` when normal-mode current-line fallback was copied.
    pub normal_line: bool,
}

/// Copies the active selection, or the current line in normal mode.
///
/// Insert/visual modes with no non-empty selection return
/// [`ClipboardFailure::NoSelection`] and leave the clipboard untouched.
pub fn copy(
    editor: &Editor,
    clipboard: &mut impl ClipboardBackend,
) -> Result<CopyReport, ClipboardFailure> {
    let info = editor.selection();
    let (text, normal_line) = if !info.ranges.is_empty() {
        let mut text = String::new();
        for (index, range) in info.ranges.iter().enumerate() {
            if index > 0 {
                text.push('\n');
            }
            text.push_str(&editor.text_in_range(*range));
        }
        (text, false)
    } else if info.mode.is_normal() {
        let line_index = editor.cursor_position().line;
        let Some(line) = editor.line(line_index) else {
            return Err(ClipboardFailure::NoSelection);
        };
        (editor.text_in_range(line.full_range).into_owned(), true)
    } else {
        return Err(ClipboardFailure::NoSelection);
    };

    if text.is_empty() {
        return Err(ClipboardFailure::NoSelection);
    }
    clipboard
        .write_text(&text)
        .map_err(ClipboardFailure::from_error)?;
    Ok(CopyReport {
        chars: text.chars().count(),
        normal_line,
    })
}

/// Copies the current selection and deletes it through `DeleteSelection`.
///
/// If there is no non-empty selection, or copying to the clipboard fails, the
/// document is left unchanged.
pub fn cut(
    editor: &mut Editor,
    clipboard: &mut impl ClipboardBackend,
) -> Result<usize, ClipboardFailure> {
    let ranges = editor.selection().ranges;
    if ranges.is_empty() {
        return Err(ClipboardFailure::NoSelection);
    }
    let mut text = String::new();
    for (index, range) in ranges.iter().enumerate() {
        if index > 0 {
            text.push('\n');
        }
        text.push_str(&editor.text_in_range(*range));
    }
    if text.is_empty() {
        return Err(ClipboardFailure::NoSelection);
    }
    clipboard
        .write_text(&text)
        .map_err(ClipboardFailure::from_error)?;
    editor.delete_selection();
    Ok(text.chars().count())
}

/// Reads clipboard text, normalizes line endings to the editor style, and
/// inserts it through `Command::InsertText`.
pub fn paste(
    editor: &mut Editor,
    clipboard: &mut impl ClipboardBackend,
) -> Result<usize, ClipboardFailure> {
    let text = clipboard
        .read_text()
        .map_err(ClipboardFailure::from_error)?
        .ok_or(ClipboardFailure::NoText)?;
    if text.is_empty() {
        return Err(ClipboardFailure::NoText);
    }
    let normalized = normalize_pasted_text(&text, editor.line_ending());
    editor.execute(Command::InsertText(normalized));
    Ok(text.chars().count())
}

/// Normalizes CRLF/CR line endings in pasted text to the editor's configured
/// line ending.
pub fn normalize_pasted_text(text: &str, line_ending: manja_editor::LineEnding) -> String {
    let lf = text.replace("\r\n", "\n").replace('\r', "\n");
    match line_ending {
        manja_editor::LineEnding::Lf => lf,
        manja_editor::LineEnding::CrLf => lf.replace('\n', "\r\n"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use manja_editor::{Mode, VisualMode};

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
        editor.move_cursor(manja_editor::Motion::Down, 1, false);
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
}

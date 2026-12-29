//! Clipboard helpers with a small backend trait for testable copy/cut/paste.
//!
//! The app supplies a GPUI clipboard adapter; unit tests use an in-memory fake.
//! Selection copies read exact ranges through `Editor::text_in_range` rather
//! than copying the whole document.

use editor::{Command, Editor};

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
pub fn normalize_pasted_text(text: &str, line_ending: editor::LineEnding) -> String {
    let lf = text.replace("\r\n", "\n").replace('\r', "\n");
    match line_ending {
        editor::LineEnding::Lf => lf,
        editor::LineEnding::CrLf => lf.replace('\n', "\r\n"),
    }
}

#[cfg(test)]
mod tests;

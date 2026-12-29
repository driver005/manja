//! Pure single-line prompt state and key translation for keyboard workflows.
//!
//! Find, save-as, and open prompts share one editable line buffer. This module
//! contains no GPUI types so buffer editing, key mapping, display formatting,
//! and path parsing are unit-testable without a window.

use std::path::PathBuf;

use crate::keymap::{KeyInput, plain_text};

/// Which keyboard workflow a prompt belongs to.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PromptKind {
    /// Incremental literal document search.
    Find,
    /// Prompt for a path passed to `Editor::save_to`.
    SaveAs,
    /// Prompt for a path passed to `Editor::open_file`.
    Open,
}

impl PromptKind {
    /// Short label shown at the start of the prompt bar.
    pub const fn title(self) -> &'static str {
        match self {
            Self::Find => "Find",
            Self::SaveAs => "Save as",
            Self::Open => "Open",
        }
    }
}

/// Editable single-line prompt buffer with a byte cursor on a character
/// boundary.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PromptBuffer {
    text: String,
    cursor: usize,
}

impl PromptBuffer {
    /// Creates an empty buffer with the cursor at offset zero.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a buffer containing `text` with the cursor at the end.
    pub fn from_text(text: impl Into<String>) -> Self {
        let text = text.into();
        let cursor = text.len();
        Self { text, cursor }
    }

    /// Returns the current buffer text.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Returns the cursor byte offset.
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Returns whether the buffer is empty.
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// Replaces the buffer text and moves the cursor to the end.
    #[cfg(test)]
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
        self.cursor = self.text.len();
    }

    /// Inserts printable text at the cursor, dropping control characters so
    /// pasted or composed newlines cannot break the single-line prompt.
    ///
    /// Returns `true` when at least one character was inserted.
    pub fn insert(&mut self, input: &str) -> bool {
        let filtered: String = input.chars().filter(|ch| !ch.is_control()).collect();
        if filtered.is_empty() {
            return false;
        }
        self.text.insert_str(self.cursor, &filtered);
        self.cursor += filtered.len();
        true
    }

    /// Deletes one character before the cursor.
    pub fn backspace(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        let previous = self.previous_boundary(self.cursor);
        self.text.replace_range(previous..self.cursor, "");
        self.cursor = previous;
        true
    }

    /// Deletes one character at the cursor.
    pub fn delete_forward(&mut self) -> bool {
        if self.cursor >= self.text.len() {
            return false;
        }
        let next = self.next_boundary(self.cursor);
        self.text.replace_range(self.cursor..next, "");
        true
    }

    /// Moves the cursor one character left.
    pub fn move_left(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        self.cursor = self.previous_boundary(self.cursor);
        true
    }

    /// Moves the cursor one character right.
    pub fn move_right(&mut self) -> bool {
        if self.cursor >= self.text.len() {
            return false;
        }
        self.cursor = self.next_boundary(self.cursor);
        true
    }

    /// Moves the cursor to the start of the buffer.
    pub fn move_home(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        self.cursor = 0;
        true
    }

    /// Moves the cursor to the end of the buffer.
    pub fn move_end(&mut self) -> bool {
        if self.cursor == self.text.len() {
            return false;
        }
        self.cursor = self.text.len();
        true
    }

    /// Replaces a UTF-16 range supplied by a platform input method, clamped to
    /// character boundaries, with printable text.
    pub fn replace_utf16_range(&mut self, range: std::ops::Range<usize>, input: &str) -> bool {
        let start = self.byte_from_utf16(range.start);
        let end = self.byte_from_utf16(range.end).max(start);
        let filtered: String = input.chars().filter(|ch| !ch.is_control()).collect();
        if start == end && filtered.is_empty() {
            return false;
        }
        self.text.replace_range(start..end, &filtered);
        self.cursor = start + filtered.len();
        true
    }

    /// Converts a UTF-16 offset into a clamped byte offset on a character
    /// boundary.
    pub fn byte_from_utf16(&self, utf16_offset: usize) -> usize {
        let mut utf16 = 0usize;
        for (byte, ch) in self.text.char_indices() {
            if utf16 >= utf16_offset {
                return byte;
            }
            utf16 += ch.len_utf16();
        }
        self.text.len()
    }

    /// Formats the buffer with a caret marker at the cursor and optional
    /// in-progress IME composition preview after the caret.
    pub fn display_with_caret(&self, preview: Option<&str>) -> String {
        let cursor = self.cursor.min(self.text.len());
        let preview: String = preview
            .unwrap_or_default()
            .chars()
            .filter(|ch| !ch.is_control())
            .collect();
        let mut display = String::with_capacity(self.text.len() + preview.len() + 3);
        display.push_str(&self.text[..cursor]);
        display.push('▏');
        display.push_str(&preview);
        display.push_str(&self.text[cursor..]);
        display
    }

    fn previous_boundary(&self, offset: usize) -> usize {
        self.text[..offset]
            .char_indices()
            .next_back()
            .map(|(index, _)| index)
            .unwrap_or(0)
    }

    fn next_boundary(&self, offset: usize) -> usize {
        let len = self.text[offset..]
            .chars()
            .next()
            .map(|ch| ch.len_utf8())
            .unwrap_or(0);
        offset + len
    }
}

/// One keyboard action understood by the prompt handler.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PromptKeyEvent {
    /// Insert printable text.
    Insert(String),
    /// Delete backward.
    Backspace,
    /// Delete forward.
    DeleteForward,
    /// Move cursor left.
    MoveLeft,
    /// Move cursor right.
    MoveRight,
    /// Move cursor to the start.
    MoveHome,
    /// Move cursor to the end.
    MoveEnd,
    /// Paste clipboard text into the prompt.
    PasteRequested,
    /// Submit the prompt; `reverse` is Shift+Enter (find previous).
    Submit {
        /// Whether Shift was held with Enter.
        reverse: bool,
    },
    /// Cancel the prompt and restore prior editor state/focus.
    Cancel,
    /// Toggle find case sensitivity (Alt+C).
    ToggleCase,
    /// Key not handled by the prompt.
    Ignore,
}

/// Translates a normalized key press into a prompt action.
///
/// Prompt handling takes precedence over the editor keymap while a prompt is
/// active, so Escape always cancels the prompt rather than leaving a modal
/// editor mode.
pub fn map_prompt_key(input: &KeyInput) -> PromptKeyEvent {
    let key = input.key.to_ascii_lowercase();
    let ctrl = input.modifiers.control || input.modifiers.platform;
    if key == "escape" {
        return PromptKeyEvent::Cancel;
    }
    if ctrl && key == "v" {
        return PromptKeyEvent::PasteRequested;
    }
    if input.modifiers.alt && !ctrl && key == "c" {
        return PromptKeyEvent::ToggleCase;
    }
    if key == "enter" || key == "return" {
        return PromptKeyEvent::Submit {
            reverse: input.modifiers.shift,
        };
    }
    if !ctrl && !input.modifiers.alt {
        match key.as_str() {
            "backspace" => return PromptKeyEvent::Backspace,
            "delete" => return PromptKeyEvent::DeleteForward,
            "left" => return PromptKeyEvent::MoveLeft,
            "right" => return PromptKeyEvent::MoveRight,
            "home" => return PromptKeyEvent::MoveHome,
            "end" => return PromptKeyEvent::MoveEnd,
            _ => {}
        }
    }
    if let Some(text) = plain_text(input) {
        return PromptKeyEvent::Insert(text);
    }
    PromptKeyEvent::Ignore
}

/// Applies a non-clipboard prompt key action to `buffer`.
///
/// Returns `true` when the buffer changed. Submit, Cancel, ToggleCase, and
/// PasteRequested are the shell's responsibility and return `false` here.
pub fn apply_buffer_key(buffer: &mut PromptBuffer, event: &PromptKeyEvent) -> bool {
    match event {
        PromptKeyEvent::Insert(text) => buffer.insert(text),
        PromptKeyEvent::Backspace => buffer.backspace(),
        PromptKeyEvent::DeleteForward => buffer.delete_forward(),
        PromptKeyEvent::MoveLeft => buffer.move_left(),
        PromptKeyEvent::MoveRight => buffer.move_right(),
        PromptKeyEvent::MoveHome => buffer.move_home(),
        PromptKeyEvent::MoveEnd => buffer.move_end(),
        PromptKeyEvent::PasteRequested
        | PromptKeyEvent::Submit { .. }
        | PromptKeyEvent::Cancel
        | PromptKeyEvent::ToggleCase
        | PromptKeyEvent::Ignore => false,
    }
}

/// Parses a non-empty path prompt value, trimming surrounding whitespace.
pub fn parse_path(input: &str) -> Option<PathBuf> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(PathBuf::from(trimmed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keymap::{KeyInput, KeyModifiers};

    fn key(name: &str) -> KeyInput {
        KeyInput::new(name, None::<String>, KeyModifiers::default())
    }

    fn key_char(name: &str, ch: &str) -> KeyInput {
        KeyInput::new(name, Some(ch), KeyModifiers::default())
    }

    fn ctrl(name: &str) -> KeyInput {
        KeyInput::new(
            name,
            None::<String>,
            KeyModifiers {
                control: true,
                ..Default::default()
            },
        )
    }

    #[test]
    fn buffer_supports_unicode_editing_and_cursor_movement() {
        let mut buffer = PromptBuffer::new();
        assert!(buffer.insert("hé"));
        assert!(buffer.insert("llo"));
        assert_eq!(buffer.text(), "héllo");
        assert_eq!(buffer.cursor(), "héllo".len());

        assert!(buffer.move_left());
        assert!(buffer.backspace());
        assert_eq!(buffer.text(), "hélo");
        assert_eq!(buffer.cursor(), 4);

        assert!(buffer.move_home());
        assert!(buffer.delete_forward());
        assert_eq!(buffer.text(), "élo");
        assert!(buffer.move_end());
        assert!(buffer.insert("!"));
        assert_eq!(buffer.text(), "élo!");
        assert!(buffer.backspace());
        assert!(buffer.backspace());
        assert!(buffer.backspace());
        assert!(buffer.backspace());
        assert!(!buffer.backspace());
        assert_eq!(buffer.text(), "");
    }

    #[test]
    fn buffer_filters_control_text_from_paste_and_replaces_utf16_range() {
        let mut buffer = PromptBuffer::new();
        assert!(!buffer.insert("\r\n\t"));
        assert!(buffer.insert("path/\nfile"));
        assert_eq!(buffer.text(), "path/file");

        buffer.set_text("héllo");
        assert_eq!(buffer.byte_from_utf16(0), 0);
        assert_eq!(buffer.byte_from_utf16(1), 1);
        assert_eq!(buffer.byte_from_utf16(2), 3);
        assert!(buffer.replace_utf16_range(1..2, "e"));
        assert_eq!(buffer.text(), "hello");
    }

    #[test]
    fn prompt_key_mapping_handles_submit_cancel_paste_and_arrows() {
        assert_eq!(
            map_prompt_key(&key_char("a", "a")),
            PromptKeyEvent::Insert("a".into())
        );
        assert_eq!(map_prompt_key(&ctrl("v")), PromptKeyEvent::PasteRequested);
        assert_eq!(
            map_prompt_key(&key("enter")),
            PromptKeyEvent::Submit { reverse: false }
        );
        let mut shift_enter = key("enter");
        shift_enter.modifiers.shift = true;
        assert_eq!(
            map_prompt_key(&shift_enter),
            PromptKeyEvent::Submit { reverse: true }
        );
        assert_eq!(map_prompt_key(&key("escape")), PromptKeyEvent::Cancel);
        assert_eq!(map_prompt_key(&key("backspace")), PromptKeyEvent::Backspace);
        assert_eq!(
            map_prompt_key(&key("delete")),
            PromptKeyEvent::DeleteForward
        );
        assert_eq!(map_prompt_key(&key("left")), PromptKeyEvent::MoveLeft);
        assert_eq!(map_prompt_key(&key("right")), PromptKeyEvent::MoveRight);
        assert_eq!(map_prompt_key(&key("home")), PromptKeyEvent::MoveHome);
        assert_eq!(map_prompt_key(&key("end")), PromptKeyEvent::MoveEnd);
        assert_eq!(
            map_prompt_key(&KeyInput::new(
                "c",
                None::<String>,
                KeyModifiers {
                    alt: true,
                    ..Default::default()
                }
            )),
            PromptKeyEvent::ToggleCase
        );
    }

    #[test]
    fn apply_buffer_key_edits_only_for_buffer_events() {
        let mut buffer = PromptBuffer::from_text("");
        assert!(apply_buffer_key(
            &mut buffer,
            &PromptKeyEvent::Insert("abc".into())
        ));
        assert!(apply_buffer_key(&mut buffer, &PromptKeyEvent::MoveLeft));
        assert!(apply_buffer_key(&mut buffer, &PromptKeyEvent::Backspace));
        assert_eq!(buffer.text(), "ac");
        assert!(!apply_buffer_key(
            &mut buffer,
            &PromptKeyEvent::Submit { reverse: false }
        ));
        assert!(!apply_buffer_key(&mut buffer, &PromptKeyEvent::Cancel));
        assert_eq!(buffer.cursor(), 1);
    }

    #[test]
    fn display_with_caret_and_preview_marks_cursor_position() {
        let mut buffer = PromptBuffer::from_text("find");
        buffer.move_left();
        buffer.move_left();
        assert_eq!(buffer.display_with_caret(None), "fi▏nd");
        assert_eq!(buffer.display_with_caret(Some("日")), "fi▏日nd");
    }

    #[test]
    fn parse_path_trims_and_rejects_empty_values() {
        assert_eq!(
            parse_path("  /tmp/demo.rs \n"),
            Some(PathBuf::from("/tmp/demo.rs"))
        );
        assert_eq!(parse_path("   "), None);
        assert_eq!(parse_path(""), None);
    }

    #[test]
    fn save_as_prompt_state_prefills_existing_path() {
        let buffer = PromptBuffer::from_text("/tmp/existing.rs");
        assert_eq!(buffer.text(), "/tmp/existing.rs");
        assert_eq!(buffer.cursor(), buffer.text().len());
        assert_eq!(
            parse_path(buffer.text()),
            Some(PathBuf::from("/tmp/existing.rs"))
        );
        assert_eq!(PromptKind::SaveAs.title(), "Save as");
    }
}

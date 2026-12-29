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

    /// Clears buffer state for explicit cleanup.
    #[allow(dead_code)]
    pub fn destroy(mut self) {
        self.text.clear();
        self.cursor = 0;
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

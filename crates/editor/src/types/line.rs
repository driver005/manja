use super::*;

/// One rendered logical line of document text.
///
/// `text` excludes the trailing `\n` or `\r\n`. `range` covers that content,
/// while `full_range` also covers the line ending when present. Text is a
/// `Cow` borrowed from the rope when the line lives in a single chunk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisplayLine<'a> {
    /// Zero-based logical line index.
    pub line: usize,
    /// Line text without its line ending.
    pub text: Cow<'a, str>,
    /// Byte range of `text` (excluding the line ending).
    pub range: TextRange,
    /// Byte range of the full line, including the line ending if present.
    pub full_range: TextRange,
    /// Whether the line ends with `\n` or `\r\n`.
    pub has_line_ending: bool,
}

impl<'a> DisplayLine<'a> {
    /// Creates a display line snapshot.
    pub fn new(
        line: usize,
        text: impl Into<Cow<'a, str>>,
        range: TextRange,
        full_range: TextRange,
        has_line_ending: bool,
    ) -> Self {
        Self {
            line,
            text: text.into(),
            range,
            full_range,
            has_line_ending,
        }
    }

    /// Returns the line text without its line ending.
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// Releases the line text storage.
    pub fn destroy(self) {
        let Self { text, .. } = self;
        drop(text);
    }
}

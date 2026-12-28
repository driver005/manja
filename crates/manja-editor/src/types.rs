//! Manja-owned value types for the editing layer.

use std::borrow::Cow;
use std::fmt;
use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};

use floem_editor_core::line_ending::LineEnding as CoreLineEnding;
use floem_editor_core::rope::Rope;

/// Monotonic document text version.
///
/// Starts at `0` when a document is opened and increases by one for every
/// buffer revision, including undo and redo.
pub type Version = u64;

/// Identifier for an open document.
///
/// Each [`Editor`](crate::Editor) receives a unique id from a process-wide
/// counter. A future multi-document host can use it to key views, syntax
/// services, and plugin state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DocumentId(u64);

impl DocumentId {
    /// Allocates the next process-unique document id.
    pub fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }

    /// Returns the raw numeric id.
    pub const fn get(self) -> u64 {
        self.0
    }
}

impl Default for DocumentId {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for DocumentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Editing mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Mode {
    /// Modal navigation mode.
    #[default]
    Normal,
    /// Text entry mode.
    Insert,
    /// Visual selection mode, with a selection shape.
    Visual(VisualMode),
}

impl Mode {
    /// Returns `true` for [`Mode::Normal`].
    pub const fn is_normal(self) -> bool {
        matches!(self, Self::Normal)
    }

    /// Returns `true` for [`Mode::Insert`].
    pub const fn is_insert(self) -> bool {
        matches!(self, Self::Insert)
    }

    /// Returns `true` for any [`Mode::Visual`] variant.
    pub const fn is_visual(self) -> bool {
        matches!(self, Self::Visual(_))
    }
}

/// Shape of a visual selection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VisualMode {
    /// Character-wise selection.
    #[default]
    Character,
    /// Whole-line selection.
    Linewise,
    /// Rectangular block selection.
    Blockwise,
}

/// Line ending style used for inserted newlines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LineEnding {
    /// Unix `\n`.
    #[default]
    Lf,
    /// Windows `\r\n`.
    CrLf,
}

impl LineEnding {
    /// Returns the line ending as a string slice.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Lf => "\n",
            Self::CrLf => "\r\n",
        }
    }

    /// Returns the byte length of the line ending.
    pub const fn byte_len(self) -> usize {
        match self {
            Self::Lf => 1,
            Self::CrLf => 2,
        }
    }

    pub(crate) const fn from_core(ending: CoreLineEnding) -> Self {
        match ending {
            CoreLineEnding::Lf => Self::Lf,
            CoreLineEnding::CrLf => Self::CrLf,
        }
    }

    pub(crate) const fn to_core(self) -> CoreLineEnding {
        match self {
            Self::Lf => CoreLineEnding::Lf,
            Self::CrLf => CoreLineEnding::CrLf,
        }
    }
}

impl fmt::Display for LineEnding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A byte range in the document.
///
/// Offsets are UTF-8 byte offsets, matching the rope and syntax interfaces.
/// Ranges produced by this crate are normalized so `start <= end`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TextRange {
    /// Inclusive start byte offset.
    pub start: usize,
    /// Exclusive end byte offset.
    pub end: usize,
}

impl TextRange {
    /// Creates an ordered range from two endpoints.
    pub fn new(start: usize, end: usize) -> Self {
        if start <= end {
            Self { start, end }
        } else {
            Self {
                start: end,
                end: start,
            }
        }
    }

    /// Creates an empty range at `offset`.
    pub const fn caret(offset: usize) -> Self {
        Self {
            start: offset,
            end: offset,
        }
    }

    /// Returns whether the range is empty.
    pub const fn is_empty(self) -> bool {
        self.start >= self.end
    }

    /// Returns the number of bytes covered by the range.
    pub const fn len(self) -> usize {
        self.end.saturating_sub(self.start)
    }

    /// Returns the range as a standard library range.
    pub const fn as_range(self) -> Range<usize> {
        self.start..self.end
    }
}

impl From<Range<usize>> for TextRange {
    fn from(range: Range<usize>) -> Self {
        Self::new(range.start, range.end)
    }
}

impl From<TextRange> for Range<usize> {
    fn from(range: TextRange) -> Self {
        range.start..range.end
    }
}

/// A UTF-8 byte offset expressed as a line and byte column.
///
/// `line` is zero-based. `byte_column` is the UTF-8 byte offset from the start
/// of that line's content, excluding the line ending. Use
/// [`Editor::offset_to_position`](crate::Editor::offset_to_position) and
/// [`Editor::position_to_offset`](crate::Editor::position_to_offset) to convert
/// between representations.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TextPosition {
    /// Zero-based logical line index.
    pub line: usize,
    /// UTF-8 byte column within the line content.
    pub byte_column: usize,
}

/// Snapshot of selection state for rendering and keymap decisions.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SelectionInfo {
    /// Current editing mode.
    pub mode: Mode,
    /// Active cursor byte offset.
    pub cursor: usize,
    /// Visual anchor byte offset, when in visual mode.
    pub anchor: Option<usize>,
    /// Non-empty selection ranges to highlight, normalized and ordered.
    pub ranges: Vec<TextRange>,
    /// One cursor position per selection region.
    pub carets: Vec<usize>,
}

impl SelectionInfo {
    /// Returns `true` when at least one non-empty range is selected.
    pub fn has_selection(&self) -> bool {
        !self.ranges.is_empty()
    }
}

/// Viewport request expressed in logical display lines.
///
/// This layer does not perform soft wrapping or folding, so a display line is
/// one logical line of the document.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Viewport {
    /// First logical line to return, zero-based.
    pub first_line: usize,
    /// Maximum number of lines to return.
    pub line_count: usize,
}

impl Viewport {
    /// Creates a viewport request.
    pub const fn new(first_line: usize, line_count: usize) -> Self {
        Self {
            first_line,
            line_count,
        }
    }
}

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

impl DisplayLine<'_> {
    /// Returns the line text without its line ending.
    pub fn as_str(&self) -> &str {
        &self.text
    }
}

/// Cursor motion understood by [`Editor::move_cursor`](crate::Editor::move_cursor)
/// and [`Command::Move`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Motion {
    /// Move one grapheme left.
    Left,
    /// Move one grapheme right.
    Right,
    /// Move one logical line up, preserving the preferred column.
    Up,
    /// Move one logical line down, preserving the preferred column.
    Down,
    /// Move to the start of the next word.
    WordForward,
    /// Move to the start of the previous word.
    WordBackward,
    /// Move to the end of the next word.
    WordEndForward,
    /// Move to the start of the current line.
    LineStart,
    /// Move to the end of the current line.
    LineEnd,
    /// Move to the first non-blank character of the current line.
    FirstNonBlank,
    /// Move to the start of the document.
    DocumentStart,
    /// Move to the end of the document.
    DocumentEnd,
    /// Move to the next paragraph boundary.
    ParagraphForward,
    /// Move to the previous paragraph boundary.
    ParagraphBackward,
    /// Jump to the matching bracket, when one exists.
    MatchPair,
}

impl Motion {
    pub(crate) const fn is_vertical(self) -> bool {
        matches!(self, Self::Up | Self::Down)
    }
}

/// A command that can be dispatched by a keymap or plugin layer.
///
/// Command values are Manja-owned; Floem command types stay private inside
/// [`Editor::execute`](crate::Editor::execute).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// Insert text at the cursor, replacing a visual selection.
    InsertText(String),
    /// Insert a line ending, carrying indentation per core newline rules.
    InsertNewline,
    /// Insert a tab character at the cursor.
    InsertTab,
    /// Delete backward (backspace) or the current selection.
    Backspace,
    /// Delete forward or the current selection.
    DeleteForward,
    /// Delete the current selection without deleting under a caret.
    DeleteSelection,
    /// Delete the current line(s).
    DeleteLine,
    /// Delete the word forward.
    DeleteWordForward,
    /// Delete the word backward.
    DeleteWordBackward,
    /// Indent the current line(s).
    Indent,
    /// Outdent the current line(s).
    Outdent,
    /// Move the current line(s) up.
    ///
    /// The core line operation acts on insert-mode selections; it is a no-op
    /// in normal mode.
    MoveLineUp,
    /// Move the current line(s) down.
    ///
    /// The core line operation acts on insert-mode selections; it is a no-op
    /// in normal mode.
    MoveLineDown,
    /// Duplicate the current line(s) above.
    ///
    /// The core line operation acts on insert-mode selections; it is a no-op
    /// in normal mode.
    DuplicateLineUp,
    /// Duplicate the current line(s) below.
    ///
    /// The core line operation acts on insert-mode selections; it is a no-op
    /// in normal mode.
    DuplicateLineDown,
    /// Join the current line with the next one.
    JoinLines,
    /// Undo the previous edit group.
    Undo,
    /// Redo the next edit group.
    Redo,
    /// Switch to a mode.
    EnterMode(Mode),
    /// Move the cursor or extend the selection.
    Move {
        /// Motion to apply.
        motion: Motion,
        /// Repetition count; `0` is treated as `1`.
        count: usize,
        /// Whether to extend a selection instead of moving a bare cursor.
        extend: bool,
    },
    /// Select the entire document.
    SelectAll,
    /// Convert all line endings to the document's configured style.
    NormalizeLineEndings,
}

/// Result of executing a command or editing operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommandResult {
    /// `true` when the document text revision changed.
    pub changed: bool,
    /// Document version after the command.
    pub version: Version,
    /// Editing mode after the command.
    pub mode: Mode,
}

/// Cheap persistent snapshot of the document rope and its version.
///
/// Cloning a [`TextSnapshot`] clones the rope's thread-safe reference-counted
/// tree, not the text bytes. A syntax service can keep the snapshot on a
/// worker thread while the editor continues editing.
#[derive(Clone)]
pub struct TextSnapshot {
    rope: Rope,
    version: Version,
}

impl TextSnapshot {
    pub(crate) fn new(rope: Rope, version: Version) -> Self {
        Self { rope, version }
    }

    /// Returns the version this snapshot was taken at.
    pub const fn version(&self) -> Version {
        self.version
    }

    /// Returns the authoritative rope for this version.
    pub fn rope(&self) -> &Rope {
        &self.rope
    }

    /// Consumes the snapshot and returns the rope.
    pub fn into_rope(self) -> Rope {
        self.rope
    }

    /// Returns the text length in bytes.
    pub fn len(&self) -> usize {
        self.rope.len()
    }

    /// Returns whether the snapshot text is empty.
    pub fn is_empty(&self) -> bool {
        self.rope.is_empty()
    }
}

impl fmt::Debug for TextSnapshot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TextSnapshot")
            .field("version", &self.version)
            .field("len", &self.rope.len())
            .finish()
    }
}

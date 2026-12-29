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

/// One contiguous text replacement emitted by the editor.
///
/// Offsets use the same conventions as `manja_syntax::ByteEdit`:
/// `start_byte..old_end_byte` is the replaced byte range in the document
/// immediately before this delta, and `start_byte..new_end_byte` is the
/// replacement range in the resulting document. `inserted` contains the
/// replacement bytes (empty for a deletion). `version` is the document
/// [`Version`] after this delta was applied.
///
/// For a single edit revision that contains several disjoint replacements,
/// all emitted deltas share the same `version`, are ordered by ascending
/// `start_byte`, and their offsets refer to the document state before that
/// revision. A later revision's offsets refer to the document after all
/// earlier revisions' deltas have been applied.
///
/// The inserted text is a persistent rope slice that shares structure with
/// the editor's document where possible, so recording a delta does not copy
/// the document or the full inserted text.
#[derive(Clone, Debug)]
pub struct EditDelta {
    /// Start byte of the replacement in the old text.
    pub start_byte: usize,
    /// End byte (exclusive) of the replaced region in the old text.
    pub old_end_byte: usize,
    /// End byte (exclusive) of the replacement in the new text.
    pub new_end_byte: usize,
    /// Replacement text inserted at [`EditDelta::start_byte`], empty for a
    /// pure deletion.
    pub inserted: Rope,
    /// Document version after this delta was applied.
    pub version: Version,
}

impl EditDelta {
    /// Number of old bytes removed by this delta.
    pub fn removed_len(&self) -> usize {
        self.old_end_byte.saturating_sub(self.start_byte)
    }

    /// Number of new bytes inserted by this delta.
    pub fn inserted_len(&self) -> usize {
        self.new_end_byte.saturating_sub(self.start_byte)
    }

    /// The replaced byte range in the old text.
    pub fn old_range(&self) -> TextRange {
        TextRange::new(self.start_byte, self.old_end_byte)
    }

    /// The replacement byte range in the new text.
    pub fn new_range(&self) -> TextRange {
        TextRange::new(self.start_byte, self.new_end_byte)
    }

    /// Returns the inserted text as a borrowed or owned string.
    pub fn inserted_text(&self) -> Cow<'_, str> {
        self.inserted.slice_to_cow(0..self.inserted.len())
    }

    /// Returns `true` for a pure insertion (`removed_len() == 0`).
    pub fn is_insert(&self) -> bool {
        self.removed_len() == 0 && self.inserted_len() > 0
    }

    /// Returns `true` for a pure deletion (`inserted_len() == 0`).
    pub fn is_delete(&self) -> bool {
        self.inserted_len() == 0 && self.removed_len() > 0
    }

    /// Returns `true` for a replacement that both removes and inserts bytes.
    pub fn is_replace(&self) -> bool {
        self.removed_len() > 0 && self.inserted_len() > 0
    }

    /// Returns `true` when the delta changes no bytes.
    pub fn is_empty(&self) -> bool {
        self.removed_len() == 0 && self.inserted_len() == 0
    }
}

impl PartialEq for EditDelta {
    fn eq(&self, other: &Self) -> bool {
        self.start_byte == other.start_byte
            && self.old_end_byte == other.old_end_byte
            && self.new_end_byte == other.new_end_byte
            && self.version == other.version
            && self.inserted_text() == other.inserted_text()
    }
}

impl Eq for EditDelta {}

/// Error returned by [`Editor::edits_since`](crate::Editor::edits_since).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditDeltaError {
    /// The requested version is newer than the editor's current version.
    FutureVersion {
        /// Version requested by the caller.
        requested: Version,
        /// Current editor version.
        current: Version,
    },
    /// The requested version predates the retained edit-delta history.
    HistoryUnavailable {
        /// Version requested by the caller.
        requested: Version,
        /// Oldest version for which complete history is still retained.
        oldest_available: Version,
        /// Current editor version.
        current: Version,
    },
}

impl fmt::Display for EditDeltaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FutureVersion { requested, current } => write!(
                f,
                "requested version {requested} is newer than current version {current}"
            ),
            Self::HistoryUnavailable {
                requested,
                oldest_available,
                current,
            } => write!(
                f,
                "edit deltas since version {requested} are unavailable; history starts at \
                 version {oldest_available} (current {current}); take a fresh snapshot"
            ),
        }
    }
}

impl std::error::Error for EditDeltaError {}

/// Options for literal text search.
///
/// Case-insensitive matching compares Unicode scalar values using their
/// `char::to_lowercase` sequences. It is locale-independent and does not
/// perform full Unicode case folding or normalization, so `"ß"` does not match
/// `"SS"` and composed/decomposed forms are not treated as equal. Matches may
/// span line endings because the search operates on scalars across the whole
/// rope.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SearchOptions {
    /// When `true`, character case must match exactly.
    pub case_sensitive: bool,
    /// When `true`, [`Editor::find_next`](crate::Editor::find_next) and
    /// [`Editor::find_previous`](crate::Editor::find_previous) wrap around the
    /// document.
    pub wrap: bool,
}

impl SearchOptions {
    /// Creates search options.
    pub const fn new(case_sensitive: bool, wrap: bool) -> Self {
        Self {
            case_sensitive,
            wrap,
        }
    }

    /// Returns options with the requested case sensitivity.
    pub const fn with_case_sensitive(mut self, case_sensitive: bool) -> Self {
        self.case_sensitive = case_sensitive;
        self
    }

    /// Returns options with wrapping enabled or disabled.
    pub const fn with_wrap(mut self, wrap: bool) -> Self {
        self.wrap = wrap;
        self
    }
}

/// One literal search match.
///
/// `range` is a byte range valid for the document at `version`. Byte offsets
/// become stale after any text edit; check [`SearchMatch::is_stale`] or use
/// [`Editor::select_search_match`](crate::Editor::select_search_match), which
/// rejects stale matches.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SearchMatch {
    /// Matched byte range in the document.
    pub range: TextRange,
    /// Position of `range.start` at `version`.
    pub start: TextPosition,
    /// Position of `range.end` at `version`.
    pub end: TextPosition,
    /// Document version this match was found in.
    pub version: Version,
}

impl SearchMatch {
    /// Returns `true` when `current_version` differs from the match version.
    pub const fn is_stale(&self, current_version: Version) -> bool {
        self.version != current_version
    }
}

/// Error returned when trying to apply a stale or invalid search match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StaleSearchMatch {
    /// Version the search match was computed at.
    pub match_version: Version,
    /// Current editor version.
    pub current_version: Version,
}

impl fmt::Display for StaleSearchMatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "search match is stale: found at version {}, current version is {}",
            self.match_version, self.current_version
        )
    }
}

impl std::error::Error for StaleSearchMatch {}

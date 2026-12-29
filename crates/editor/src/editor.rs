//! Single-document editor kernel wrapping `floem-editor-core`.

use std::borrow::Cow;
use std::fmt;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use floem_editor_core::buffer::{Buffer, InvalLines, rope_text::RopeText};
use floem_editor_core::command::EditCommand;
use floem_editor_core::cursor::{Cursor, CursorAffinity, CursorMode};
use floem_editor_core::editor::{Action, EditConf};
use floem_editor_core::mode::{Mode as CoreMode, VisualMode as CoreVisualMode};
use floem_editor_core::register::{Clipboard, Register};
use floem_editor_core::rope::{Rope, RopeDelta};
use floem_editor_core::selection::Selection;
use floem_editor_core::word::WordCursor;

use crate::error::{EditDeltaError, EditorError, StaleSearchMatch};
use crate::history::{EditDeltaLog, deltas_from_revision};
use crate::search::SearchMatches;
use crate::types::{
    Command, CommandResult, DisplayLine, DocumentId, EditDelta, LineEnding, Mode, Motion,
    SearchMatch, SearchOptions, SelectionInfo, TextPosition, TextRange, TextSnapshot, Version,
    Viewport, VisualMode,
};

/// Clipboard sink used where the core API requires one but Manja exposes no
/// clipboard commands yet.
struct NullClipboard;

impl Clipboard for NullClipboard {
    fn get_string(&mut self) -> Option<String> {
        None
    }

    fn put_string(&mut self, _s: impl AsRef<str>) {}
}

/// Returns whether normalizing `rope` to `ending` would change any bytes.
///
/// The core `LineEnding::normalize_delta` reports a delta for some texts that
/// already use the requested ending, which would advance the buffer revision
/// with a no-op edit. Checking first keeps version increments tied to real
/// text changes.
fn needs_line_ending_normalization(rope: &Rope, ending: LineEnding) -> bool {
    match ending {
        LineEnding::Lf => rope.iter_chunks(..).any(|chunk| chunk.contains('\r')),
        LineEnding::CrLf => {
            let mut previous_was_cr = false;
            for chunk in rope.iter_chunks(..) {
                for &byte in chunk.as_bytes() {
                    if byte == b'\n' && !previous_was_cr {
                        return true;
                    }
                    if previous_was_cr && byte != b'\n' {
                        return true;
                    }
                    previous_was_cr = byte == b'\r';
                }
            }
            previous_was_cr
        }
    }
}

fn write_rope(path: &Path, rope: &Rope) -> std::io::Result<()> {
    let file = File::create(path)?;
    let mut writer = BufWriter::new(file);
    for chunk in rope.iter_chunks(..) {
        writer.write_all(chunk.as_bytes())?;
    }
    writer.flush()
}

fn visual_from_core(visual: CoreVisualMode) -> VisualMode {
    match visual {
        CoreVisualMode::Normal => VisualMode::Character,
        CoreVisualMode::Linewise => VisualMode::Linewise,
        CoreVisualMode::Blockwise => VisualMode::Blockwise,
    }
}

fn visual_to_core(visual: VisualMode) -> CoreVisualMode {
    match visual {
        VisualMode::Character => CoreVisualMode::Normal,
        VisualMode::Linewise => CoreVisualMode::Linewise,
        VisualMode::Blockwise => CoreVisualMode::Blockwise,
    }
}

/// Single-document editor state: text buffer, cursor/selection, registers,
/// undo history, and the optional backing file path.
///
/// `Editor` is UI-independent. It owns the authoritative rope through the
/// wrapped Floem buffer; callers never touch Floem types directly except the
/// shared [`Rope`](crate::Rope) exposed for syntax.
pub struct Editor {
    pub(super) id: DocumentId,
    pub(super) buffer: Buffer,
    pub(super) cursor: Cursor,
    pub(super) register: Register,
    pub(super) path: Option<PathBuf>,
    /// Preferred grapheme column retained across consecutive vertical moves.
    pub(super) desired_column: Option<usize>,
    /// Monotonic version of actual text changes. This stays in sync with the
    /// core buffer for real edits but ignores identity edits that the core
    /// records as revisions.
    pub(super) version: Version,
    /// Bounded log of exact text deltas for incremental syntax consumers.
    pub(super) edit_log: EditDeltaLog,
}

impl Editor {
    /// Creates a document from in-memory text.
    ///
    /// The initial mode is [`Mode::Normal`] with the cursor at offset `0`.
    /// A new unique [`DocumentId`] is allocated.
    pub fn new(text: impl AsRef<str>) -> Self {
        let buffer = Buffer::new(Rope::from(text.as_ref()));
        let cursor = Cursor::new(
            CursorMode::Normal {
                offset: 0,
                affinity: CursorAffinity::Backward,
            },
            None,
            None,
        );
        Self {
            id: DocumentId::new(),
            buffer,
            cursor,
            register: Register::default(),
            path: None,
            desired_column: None,
            version: 0,
            edit_log: EditDeltaLog::default(),
        }
    }

    /// Loads a UTF-8 text file synchronously and records its path.
    ///
    /// Returns [`EditorError::ReadFile`] when reading or UTF-8 decoding fails.
    pub fn open_file(path: impl AsRef<Path>) -> Result<Self, EditorError> {
        let path = path.as_ref();
        let content = fs::read_to_string(path).map_err(|source| EditorError::ReadFile {
            path: path.to_path_buf(),
            source,
        })?;
        let mut editor = Self::new(content);
        editor.path = Some(path.to_path_buf());
        Ok(editor)
    }

    /// Returns the document id.
    pub fn id(&self) -> DocumentId {
        self.id
    }

    /// Returns the current backing file path, if the document is associated
    /// with one.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Returns `true` when the text differs from the last loaded or saved
    /// state.
    pub fn is_dirty(&self) -> bool {
        !self.buffer.is_pristine()
    }

    /// Returns the current monotonic text [`Version`].
    ///
    /// The version increases on every text edit, undo, and redo, and stays
    /// unchanged for movement, selection, mode switches, and saves.
    pub fn version(&self) -> Version {
        self.version
    }

    /// Returns the authoritative rope without copying.
    ///
    /// This is the same persistent `floem_rope::Rope` type used by
    /// `floem-editor-core`.
    pub fn rope(&self) -> &Rope {
        self.buffer.text()
    }

    /// Returns a cheap persistent snapshot of the rope and its version for a
    /// syntax service or worker thread.
    pub fn snapshot(&self) -> TextSnapshot {
        TextSnapshot::new(self.buffer.text().clone(), self.version())
    }

    /// Returns the exact text deltas emitted after `from_version`.
    ///
    /// - `from_version == self.version()` returns an empty list.
    /// - Versions increase monotonically. Every emitted [`EditDelta`] carries
    ///   the document version after that delta.
    /// - Deltas are ordered as applied. When one edit revision contains several
    ///   disjoint replacements, all of them share the same version, are ordered
    ///   by ascending old-document byte offset, and use offsets in the document
    ///   before that revision. Later revisions use offsets in the document
    ///   after all previous revisions' deltas.
    /// - Identity/no-op edits emit no deltas.
    /// - A fresh editor has complete history from version `0`. The log retains
    ///   at most 512 delta records and roughly 4 MiB of inserted bytes; trimming
    ///   drops whole oldest revision groups. The newest revision group is
    ///   always retained even if a single revision exceeds those budgets.
    /// - If `from_version` predates retained history,
    ///   [`EditDeltaError::HistoryUnavailable`] is returned and the caller
    ///   must take a fresh [`Editor::snapshot`] and reparse. Asking for a
    ///   version newer than the current version returns
    ///   [`EditDeltaError::FutureVersion`].
    ///
    /// Inserted text uses persistent rope structure shared with the document
    /// where possible; the log does not keep a second full document copy.
    pub fn edits_since(&self, from_version: Version) -> Result<Vec<EditDelta>, EditDeltaError> {
        self.edit_log.edits_since(from_version, self.version())
    }

    /// Clears retained edit deltas and marks history unavailable before the
    /// current version.
    ///
    /// Syntax consumers must take a new snapshot after this call. The document
    /// text, version, undo history, and cursor are unchanged.
    pub fn clear_edit_history(&mut self) {
        self.edit_log.clear(self.version());
    }

    /// Returns the full document text as an owned string.
    ///
    /// Prefer [`Editor::rope`] or [`Editor::snapshot`] when shuttling text to
    /// syntax; this allocates a full copy and is intended for export or small
    /// documents.
    pub fn text(&self) -> String {
        self.buffer.text().to_string()
    }

    /// Saves the document to its recorded path.
    ///
    /// Returns [`EditorError::NoPath`] when no path is recorded; use
    /// [`Editor::save_to`] to supply one.
    pub fn save(&mut self) -> Result<(), EditorError> {
        let path = self.path.clone().ok_or(EditorError::NoPath)?;
        self.write_to(&path)
    }

    /// Saves the document to `path` and records that path on success.
    pub fn save_to(&mut self, path: impl AsRef<Path>) -> Result<(), EditorError> {
        self.write_to(path.as_ref())
    }

    pub(super) fn write_to(&mut self, path: &Path) -> Result<(), EditorError> {
        write_rope(path, self.buffer.text()).map_err(|source| EditorError::WriteFile {
            path: path.to_path_buf(),
            source,
        })?;
        self.path = Some(path.to_path_buf());
        self.buffer.set_pristine();
        Ok(())
    }

    /// Returns the configured line ending used for inserted newlines.
    pub fn line_ending(&self) -> LineEnding {
        LineEnding::from_core(self.buffer.line_ending())
    }

    /// Sets the line ending used for subsequent inserted newlines.
    ///
    /// Existing text is not rewritten; use [`Command::NormalizeLineEndings`]
    /// to rewrite it.
    pub fn set_line_ending(&mut self, ending: LineEnding) {
        self.buffer.set_line_ending(ending.to_core());
    }

    /// Returns the current editing mode.
    pub fn mode(&self) -> Mode {
        match self.cursor.get_mode() {
            CoreMode::Normal => Mode::Normal,
            CoreMode::Insert => Mode::Insert,
            CoreMode::Visual(visual) => Mode::Visual(visual_from_core(visual)),
            CoreMode::Terminal => Mode::Normal,
        }
    }

    /// Returns the active cursor byte offset.
    pub fn cursor_offset(&self) -> usize {
        self.cursor.offset()
    }

    /// Returns the active cursor as a line and UTF-8 byte column.
    pub fn cursor_position(&self) -> TextPosition {
        self.offset_to_position(self.cursor_offset())
    }

    /// Returns the number of logical lines, including the empty trailing line
    /// after a final line ending.
    pub fn line_count(&self) -> usize {
        self.buffer.num_lines()
    }

    /// Returns one display line by zero-based logical line index.
    ///
    /// Returns `None` when `line` is past the last line. The returned text
    /// excludes the line ending; see [`DisplayLine`].
    pub fn line(&self, line: usize) -> Option<DisplayLine<'_>> {
        if line >= self.line_count() {
            return None;
        }
        let start = self.buffer.offset_of_line(line);
        let content_end = self.buffer.line_end_offset(line, true);
        let full_end = self.buffer.offset_of_line(line + 1);
        let has_line_ending = full_end > content_end;
        let text = self.buffer.slice_to_cow(start..content_end);
        Some(DisplayLine {
            line,
            text,
            range: TextRange {
                start,
                end: content_end,
            },
            full_range: TextRange {
                start,
                end: full_end,
            },
            has_line_ending,
        })
    }

    /// Returns the requested viewport of logical display lines.
    ///
    /// The returned lines are clamped to the document. This layer has no soft
    /// wrap or folding; each display line is one logical line.
    pub fn visible_lines(&self, viewport: Viewport) -> Vec<DisplayLine<'_>> {
        let count = self.line_count();
        let start = viewport.first_line.min(count);
        let end = start.saturating_add(viewport.line_count).min(count);
        (start..end).filter_map(|line| self.line(line)).collect()
    }

    /// Returns the text in a byte range as a borrowed or allocated `Cow`.
    ///
    /// Range endpoints are clamped to the document and snapped to character
    /// boundaries. Reversed ranges are normalized.
    pub fn text_in_range(&self, range: TextRange) -> Cow<'_, str> {
        let low = range.start.min(range.end);
        let high = range.start.max(range.end);
        let start = self.clamp_offset(low);
        let end = self.clamp_offset(high).max(start);
        self.buffer.slice_to_cow(start..end)
    }

    /// Converts a byte offset into a line and UTF-8 byte column.
    ///
    /// The offset is clamped to the document and snapped to a character
    /// boundary.
    pub fn offset_to_position(&self, offset: usize) -> TextPosition {
        let offset = self.clamp_offset(offset);
        let line = self.buffer.line_of_offset(offset);
        let line_start = self.buffer.offset_of_line(line);
        TextPosition {
            line,
            byte_column: offset.saturating_sub(line_start),
        }
    }

    /// Converts a line and UTF-8 byte column into a byte offset.
    ///
    /// Lines past the end clamp to the last line, and columns clamp to line
    /// content (never inside a line ending or a UTF-8 code point).
    pub fn position_to_offset(&self, position: TextPosition) -> usize {
        let line = position.line.min(self.buffer.last_line());
        self.buffer.offset_of_line_col(line, position.byte_column)
    }

    /// Returns selection and cursor state for rendering and keymaps.
    pub fn selection(&self) -> SelectionInfo {
        let mode = self.mode();
        let cursor = self.cursor.offset();
        let (anchor, mut ranges, carets) = match &self.cursor.mode {
            CursorMode::Normal { offset, .. } => (None, Vec::new(), vec![*offset]),
            CursorMode::Visual { start, end, .. } => {
                let selection = self.cursor.edit_selection(&self.buffer);
                let ranges = selection
                    .regions()
                    .iter()
                    .map(|region| TextRange::new(region.start, region.end))
                    .filter(|range| !range.is_empty())
                    .collect::<Vec<_>>();
                (Some(*start), ranges, vec![*end])
            }
            CursorMode::Insert(selection) => {
                let mut ranges = Vec::new();
                let mut carets = Vec::new();
                for region in selection.regions() {
                    let range = TextRange::new(region.start, region.end);
                    if !range.is_empty() {
                        ranges.push(range);
                    }
                    carets.push(region.end);
                }
                (None, ranges, carets)
            }
        };
        ranges.sort_by_key(|range| (range.start, range.end));
        SelectionInfo {
            mode,
            cursor,
            anchor,
            ranges,
            carets,
        }
    }

    /// Returns the selected text across all non-empty selection ranges in
    /// document order.
    ///
    /// Returns an empty string when nothing is selected. A single selection is
    /// borrowed from the rope when it lives in one chunk; multiple selections
    /// are concatenated without separators into an owned string. Only selected
    /// ranges are copied, never the whole document.
    pub fn selected_text(&self) -> Cow<'_, str> {
        let selection = self.selection();
        match selection.ranges.as_slice() {
            [] => Cow::Borrowed(""),
            [only] => self.text_in_range(*only),
            ranges => {
                let mut text = String::new();
                for range in ranges {
                    text.push_str(&self.text_in_range(*range));
                }
                Cow::Owned(text)
            }
        }
    }

    /// Replaces the current selection using the same edit path as typing.
    ///
    /// With no selection and non-empty `text`, this inserts at the cursor and
    /// enters insert mode. With a selection and empty `text`, this deletes the
    /// selection. With neither, it is a no-op.
    pub fn replace_selection(&mut self, text: &str) -> CommandResult {
        if self.selection().has_selection() {
            if text.is_empty() {
                return self.delete_selection();
            }
        } else if text.is_empty() {
            let before = self.version();
            return self.result(before);
        }
        self.insert_text(text)
    }

    /// Sets the selection to an exact byte range.
    ///
    /// Range endpoints are clamped to the document and snapped to UTF-8
    /// character boundaries. An empty range collapses to a caret. In insert
    /// mode the selection is exact bytes; in normal/visual mode the range is
    /// represented by a characterwise visual selection, which snaps to
    /// grapheme boundaries if the endpoints split a grapheme cluster. This
    /// does not edit text.
    pub fn select_range(&mut self, range: TextRange) -> CommandResult {
        let before = self.version();
        let low = self.clamp_offset(range.start.min(range.end));
        let high = self.clamp_offset(range.start.max(range.end)).max(low);
        let affinity = self.cursor.affinity();
        let insert = matches!(&self.cursor.mode, CursorMode::Insert(_));
        if low == high {
            if insert {
                self.cursor.mode = CursorMode::Insert(Selection::caret(low, affinity));
            } else {
                let offset = self.clamp_cursor_for_mode(low, Mode::Normal);
                self.cursor.mode = CursorMode::Normal { offset, affinity };
            }
        } else if insert {
            self.cursor.mode = CursorMode::Insert(Selection::region(low, high, affinity));
        } else {
            let head = self
                .buffer
                .text()
                .prev_grapheme_offset(high)
                .unwrap_or(low)
                .max(low);
            self.cursor.mode = CursorMode::Visual {
                start: low,
                end: head,
                mode: CoreVisualMode::Normal,
                affinity,
            };
        }
        self.buffer.reset_edit_type();
        self.desired_column = None;
        self.result(before)
    }

    /// Returns a lazy iterator of non-overlapping literal matches.
    ///
    /// The iterator scans rope chunks without copying the document. Matches
    /// are ordered left-to-right and never overlap. An empty query yields no
    /// matches. See [`SearchOptions`] for case-insensitivity semantics and
    /// [`SearchMatches`] for iteration behavior.
    pub fn search_iter(&self, query: &str, options: SearchOptions) -> SearchMatches<'_> {
        SearchMatches::new(self.buffer.text(), query, options, self.version())
    }

    /// Collects all non-overlapping literal matches in document order.
    ///
    /// For large documents or large match sets, prefer [`Editor::search_iter`]
    /// so results can be bounded or consumed lazily. An empty query returns an
    /// empty vector.
    pub fn find_all(&self, query: &str, options: SearchOptions) -> Vec<SearchMatch> {
        self.search_iter(query, options).collect()
    }

    /// Finds the next literal match starting at or after byte offset `from`.
    ///
    /// `from` is clamped and snapped to a UTF-8 boundary. The scan starts at
    /// `from`, so a match starting exactly at `from` is included. When
    /// `options.wrap` is true and no match exists from `from` onward, the first
    /// match in the document is returned. Empty queries return `None`.
    pub fn find_next(
        &self,
        query: &str,
        from: usize,
        options: SearchOptions,
    ) -> Option<SearchMatch> {
        if query.is_empty() {
            return None;
        }
        let from = self.clamp_offset(from);
        let mut matches =
            SearchMatches::starting_at(self.buffer.text(), query, options, self.version(), from);
        if let Some(found) = matches.next() {
            return Some(found);
        }
        if options.wrap && from > 0 {
            return self.search_iter(query, options).next();
        }
        None
    }

    /// Finds the previous literal match ending at or before byte offset `from`.
    ///
    /// `from` is clamped and snapped to a UTF-8 boundary. When `options.wrap`
    /// is true and no match ends at or before `from`, the last match in the
    /// document is returned. Empty queries return `None`.
    pub fn find_previous(
        &self,
        query: &str,
        from: usize,
        options: SearchOptions,
    ) -> Option<SearchMatch> {
        if query.is_empty() {
            return None;
        }
        let from = self.clamp_offset(from);
        let mut last_before = None;
        let mut last_any = None;
        for found in self.search_iter(query, options) {
            if found.range.end <= from {
                last_before = Some(found);
            }
            last_any = Some(found);
        }
        last_before.or_else(|| options.wrap.then_some(last_any).flatten())
    }

    /// Selects a search match if it still belongs to the current version.
    ///
    /// Returns [`StaleSearchMatch`] when any text edit happened after the
    /// match was found. The host can use [`SearchMatch::start`] (line and
    /// column) to scroll the viewport to the match line after selection.
    pub fn select_search_match(
        &mut self,
        found: &SearchMatch,
    ) -> Result<CommandResult, StaleSearchMatch> {
        let current = self.version();
        if found.version != current {
            return Err(StaleSearchMatch {
                match_version: found.version,
                current_version: current,
            });
        }
        Ok(self.select_range(found.range))
    }

    /// Executes a keymap- or plugin-dispatched command.
    pub fn execute(&mut self, command: Command) -> CommandResult {
        let before = self.version();
        self.execute_inner(command);
        self.result(before)
    }

    /// Inserts text at the cursor.
    ///
    /// If the editor is not in insert mode, it switches to insert mode first;
    /// in visual mode the selected text is replaced. Consecutive insertions
    /// share an undo group until a boundary such as movement or
    /// [`Editor::break_undo_group`].
    pub fn insert_text(&mut self, text: &str) -> CommandResult {
        let before = self.version();
        self.insert_text_inner(text);
        self.result(before)
    }

    /// Inserts a line ending, carrying indentation according to the core
    /// newline rules.
    pub fn insert_newline(&mut self) -> CommandResult {
        self.execute(Command::InsertNewline)
    }

    /// Inserts a tab character at the cursor, replacing a visual selection.
    pub fn insert_tab(&mut self) -> CommandResult {
        self.execute(Command::InsertTab)
    }

    /// Deletes backward in insert mode, or the character/selection under the
    /// cursor in normal mode.
    pub fn backspace(&mut self) -> CommandResult {
        self.execute(Command::Backspace)
    }

    /// Deletes forward or the current selection.
    pub fn delete_forward(&mut self) -> CommandResult {
        self.execute(Command::DeleteForward)
    }

    /// Deletes the selected text, if any.
    pub fn delete_selection(&mut self) -> CommandResult {
        self.execute(Command::DeleteSelection)
    }

    /// Undoes the last edit group.
    pub fn undo(&mut self) -> CommandResult {
        self.execute(Command::Undo)
    }

    /// Redoes the last undone edit group.
    pub fn redo(&mut self) -> CommandResult {
        self.execute(Command::Redo)
    }

    /// Switches to `mode`.
    ///
    /// Switching from insert to normal applies the core modal cursor step
    /// (one grapheme left within the line). Note that entering insert mode
    /// from visual mode clears the visual selection, matching the core
    /// command semantics.
    pub fn set_mode(&mut self, mode: Mode) -> CommandResult {
        let before = self.version();
        self.set_mode_inner(mode);
        self.result(before)
    }

    /// Moves the cursor by `motion` repeated `count` times (`0` means `1`).
    ///
    /// When `extend` is true in normal or insert mode, a selection is created
    /// or extended. In visual mode the selection head always moves while the
    /// anchor remains fixed.
    pub fn move_cursor(&mut self, motion: Motion, count: usize, extend: bool) -> CommandResult {
        self.execute(Command::Move {
            motion,
            count,
            extend,
        })
    }

    /// Collapses to a caret at `offset` and exits visual mode if active.
    ///
    /// Offsets are clamped to the document, snapped to a character boundary,
    /// and kept on a character in normal/visual mode or on a content boundary
    /// in insert mode.
    pub fn set_cursor(&mut self, offset: usize) -> CommandResult {
        let before = self.version();
        self.set_cursor_inner(offset);
        self.result(before)
    }

    /// Selects from `anchor` to `head` in visual mode.
    ///
    /// Preserves the current visual shape when already visual, otherwise uses
    /// [`VisualMode::Character`].
    pub fn select(&mut self, anchor: usize, head: usize) -> CommandResult {
        let before = self.version();
        self.select_inner(anchor, head);
        self.result(before)
    }

    /// Selects from `anchor` to `head` in the given visual mode.
    pub fn select_with_mode(
        &mut self,
        anchor: usize,
        head: usize,
        visual_mode: VisualMode,
    ) -> CommandResult {
        let before = self.version();
        self.select_with_mode_inner(anchor, head, visual_mode);
        self.result(before)
    }

    /// Selects the whole document.
    ///
    /// In insert mode this sets an insert selection over the text; otherwise
    /// it enters visual mode over the document.
    pub fn select_all(&mut self) -> CommandResult {
        let before = self.version();
        self.select_all_inner();
        self.result(before)
    }

    /// Ends the current undo group so the next edit starts a new one.
    ///
    /// Movement, selection changes, mode changes, and edits with a different
    /// core edit type already end groups. This method exposes the seam for
    /// callers that need explicit boundaries (for example, a modal host
    /// closing an insert session).
    pub fn break_undo_group(&mut self) {
        self.buffer.reset_edit_type();
    }

    pub(super) fn edit_conf() -> EditConf<'static> {
        EditConf {
            comment_token: "//",
            modal: true,
            smart_tab: false,
            keep_indent: true,
            auto_indent: true,
        }
    }

    pub(super) fn result(&self, before: Version) -> CommandResult {
        let version = self.version();
        CommandResult {
            changed: version != before,
            version,
            mode: self.mode(),
        }
    }

    pub(super) fn record_core_edits(&mut self, results: Vec<(Rope, RopeDelta, InvalLines)>) {
        for (old_text, delta, _invalidated) in results {
            let next_version = self.version + 1;
            let mut deltas = deltas_from_revision(&delta, next_version);
            // A replacement can be byte-identical to the old text (for example
            // replacing a selection with the same string). Treat those hunks as
            // no-ops so callers never receive a delta that changes nothing.
            deltas.retain(|change| {
                old_text.slice_to_cow(change.start_byte..change.old_end_byte)
                    != change.inserted_text()
            });
            if !deltas.is_empty() {
                self.version = next_version;
                self.edit_log.push_batch(deltas);
            }
        }
    }

    pub(super) fn execute_inner(&mut self, command: Command) {
        match command {
            Command::InsertText(text) => self.insert_text_inner(&text),
            Command::InsertNewline => {
                self.ensure_insert_selection();
                self.run_edit(EditCommand::InsertNewLine, true);
            }
            Command::InsertTab => {
                self.ensure_insert_selection();
                self.run_edit(EditCommand::InsertTab, true);
            }
            Command::Backspace => self.run_edit(EditCommand::DeleteBackward, true),
            Command::DeleteForward => self.run_edit(EditCommand::DeleteForward, true),
            Command::DeleteSelection => self.run_edit(EditCommand::DeleteSelection, true),
            Command::DeleteLine => self.run_edit(EditCommand::DeleteLine, true),
            Command::DeleteWordForward => self.run_edit(EditCommand::DeleteWordForward, true),
            Command::DeleteWordBackward => self.run_edit(EditCommand::DeleteWordBackward, true),
            Command::Indent => self.run_edit(EditCommand::IndentLine, true),
            Command::Outdent => self.run_edit(EditCommand::OutdentLine, true),
            Command::MoveLineUp => self.run_edit(EditCommand::MoveLineUp, true),
            Command::MoveLineDown => self.run_edit(EditCommand::MoveLineDown, true),
            Command::DuplicateLineUp => self.run_edit(EditCommand::DuplicateLineUp, true),
            Command::DuplicateLineDown => self.run_edit(EditCommand::DuplicateLineDown, true),
            Command::JoinLines => self.run_edit(EditCommand::JoinLines, true),
            Command::Undo => self.run_edit(EditCommand::Undo, false),
            Command::Redo => self.run_edit(EditCommand::Redo, false),
            Command::EnterMode(mode) => self.set_mode_inner(mode),
            Command::Move {
                motion,
                count,
                extend,
            } => self.move_cursor_inner(motion, count, extend),
            Command::SelectAll => self.select_all_inner(),
            Command::NormalizeLineEndings => {
                if needs_line_ending_normalization(
                    self.buffer.text(),
                    LineEnding::from_core(self.buffer.line_ending()),
                ) {
                    self.run_edit(EditCommand::NormalizeLineEndings, true);
                }
            }
        }
    }

    pub(super) fn insert_text_inner(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        self.ensure_insert_selection();
        let prev_unmatched = |buffer: &Buffer, c: char, offset: usize| {
            WordCursor::new(buffer.text(), offset).previous_unmatched(c)
        };
        let results = Action::insert(
            &mut self.cursor,
            &mut self.buffer,
            text,
            &prev_unmatched,
            false,
            false,
        );
        self.record_core_edits(results);
        self.desired_column = None;
    }

    pub(super) fn ensure_insert_selection(&mut self) {
        if matches!(&self.cursor.mode, CursorMode::Insert(_)) {
            return;
        }
        match self.cursor.mode.clone() {
            CursorMode::Normal { offset, affinity } => {
                self.cursor.mode = CursorMode::Insert(Selection::caret(offset, affinity));
            }
            CursorMode::Visual { .. } => {
                let selection = self.cursor.edit_selection(&self.buffer);
                self.cursor.mode = CursorMode::Insert(selection);
            }
            CursorMode::Insert(_) => return,
        }
        self.buffer.reset_edit_type();
        self.desired_column = None;
    }

    pub(super) fn run_edit(&mut self, edit_command: EditCommand, record_cursor: bool) {
        let before_mode = self.cursor.mode.clone();
        let before = self.version();
        let mut clipboard = NullClipboard;
        let conf = Self::edit_conf();
        let results = Action::do_edit(
            &mut self.cursor,
            &mut self.buffer,
            &edit_command,
            &mut clipboard,
            &mut self.register,
            conf,
        );
        self.record_core_edits(results);
        if record_cursor && self.version() != before {
            self.buffer.set_cursor_before(before_mode);
            self.buffer.set_cursor_after(self.cursor.mode.clone());
        }
        self.desired_column = None;
    }

    pub(super) fn set_mode_inner(&mut self, target: Mode) {
        if self.mode() == target {
            return;
        }
        let current = self.cursor.mode.clone();
        match target {
            Mode::Visual(kind) if matches!(current, CursorMode::Visual { .. }) => {
                if let CursorMode::Visual { mode, .. } = &mut self.cursor.mode {
                    *mode = visual_to_core(kind);
                }
            }
            _ => {
                let edit_command = match target {
                    Mode::Normal => EditCommand::NormalMode,
                    Mode::Insert => EditCommand::InsertMode,
                    Mode::Visual(VisualMode::Character) => EditCommand::ToggleVisualMode,
                    Mode::Visual(VisualMode::Linewise) => EditCommand::ToggleLinewiseVisualMode,
                    Mode::Visual(VisualMode::Blockwise) => EditCommand::ToggleBlockwiseVisualMode,
                };
                let mut clipboard = NullClipboard;
                let conf = Self::edit_conf();
                let results = Action::do_edit(
                    &mut self.cursor,
                    &mut self.buffer,
                    &edit_command,
                    &mut clipboard,
                    &mut self.register,
                    conf,
                );
                self.record_core_edits(results);
            }
        }
        self.buffer.reset_edit_type();
        self.desired_column = None;
    }

    pub(super) fn set_cursor_inner(&mut self, offset: usize) {
        let insert = matches!(&self.cursor.mode, CursorMode::Insert(_));
        let mode = if insert { Mode::Insert } else { Mode::Normal };
        let offset = self.clamp_cursor_for_mode(offset, mode);
        let affinity = self.cursor.affinity();
        if insert {
            self.cursor.mode = CursorMode::Insert(Selection::caret(offset, affinity));
        } else {
            self.cursor.mode = CursorMode::Normal { offset, affinity };
        }
        self.buffer.reset_edit_type();
        self.desired_column = None;
    }

    pub(super) fn select_inner(&mut self, anchor: usize, head: usize) {
        let visual_mode = match self.mode() {
            Mode::Visual(kind) => kind,
            _ => VisualMode::Character,
        };
        self.select_with_mode_inner(anchor, head, visual_mode);
    }

    pub(super) fn select_with_mode_inner(
        &mut self,
        anchor: usize,
        head: usize,
        visual_mode: VisualMode,
    ) {
        let mode = Mode::Visual(visual_mode);
        let anchor = self.clamp_cursor_for_mode(anchor, mode);
        let head = self.clamp_cursor_for_mode(head, mode);
        let affinity = self.cursor.affinity();
        self.cursor.mode = CursorMode::Visual {
            start: anchor,
            end: head,
            mode: visual_to_core(visual_mode),
            affinity,
        };
        self.buffer.reset_edit_type();
        self.desired_column = None;
    }

    pub(super) fn select_all_inner(&mut self) {
        if matches!(&self.cursor.mode, CursorMode::Insert(_)) {
            let len = self.buffer.len();
            let affinity = self.cursor.affinity();
            let selection = if len == 0 {
                Selection::caret(0, affinity)
            } else {
                Selection::region(0, len, affinity)
            };
            self.cursor.mode = CursorMode::Insert(selection);
            self.buffer.reset_edit_type();
            self.desired_column = None;
        } else {
            let kind = match self.mode() {
                Mode::Visual(kind) => kind,
                _ => VisualMode::Character,
            };
            self.select_with_mode_inner(0, self.buffer.len(), kind);
        }
    }

    pub(super) fn move_cursor_inner(&mut self, motion: Motion, count: usize, extend: bool) {
        let count = count.max(1);
        let from = self.cursor.offset();
        let old_mode = self.mode();
        let target = self.motion_target(motion, count, from, old_mode);
        let target = self.clamp_cursor_for_mode(target, old_mode);
        let affinity = self.cursor.affinity();
        let current = self.cursor.mode.clone();
        match current {
            CursorMode::Normal { .. } => {
                if extend {
                    self.cursor.mode = CursorMode::Visual {
                        start: from,
                        end: target,
                        mode: CoreVisualMode::Normal,
                        affinity,
                    };
                } else {
                    self.cursor.mode = CursorMode::Normal {
                        offset: target,
                        affinity,
                    };
                }
            }
            CursorMode::Visual { start, mode, .. } => {
                self.cursor.mode = CursorMode::Visual {
                    start,
                    end: target,
                    mode,
                    affinity,
                };
            }
            CursorMode::Insert(selection) => {
                if extend {
                    let anchor = if selection.regions().len() == 1 {
                        let region = selection.regions()[0];
                        if region.is_caret() {
                            from
                        } else {
                            region.start
                        }
                    } else {
                        from
                    };
                    self.cursor.mode =
                        CursorMode::Insert(Selection::region(anchor, target, affinity));
                } else {
                    self.cursor.mode = CursorMode::Insert(Selection::caret(target, affinity));
                }
            }
        }
        self.buffer.reset_edit_type();
        if !motion.is_vertical() {
            self.desired_column = None;
        }
    }

    pub(super) fn motion_target(
        &mut self,
        motion: Motion,
        count: usize,
        from: usize,
        mode: Mode,
    ) -> usize {
        if motion.is_vertical() {
            return self.vertical_target(motion, from, count, mode);
        }
        self.desired_column = None;
        let move_mode = if mode.is_insert() {
            CoreMode::Insert
        } else {
            CoreMode::Normal
        };
        match motion {
            Motion::Left => self.buffer.move_left(from, move_mode, count),
            Motion::Right => self.buffer.move_right(from, move_mode, count),
            Motion::WordForward => RopeText::move_n_words_forward(&self.buffer, from, count),
            Motion::WordBackward => {
                RopeText::move_n_words_backward(&self.buffer, from, count, move_mode)
            }
            Motion::WordEndForward => {
                RopeText::move_n_wordends_forward(&self.buffer, from, count, mode.is_insert())
            }
            Motion::LineStart => {
                let line = self.buffer.line_of_offset(from);
                self.buffer.offset_of_line(line)
            }
            Motion::LineEnd => {
                let line = self.buffer.line_of_offset(from);
                self.buffer.line_end_offset(line, mode.is_insert())
            }
            Motion::FirstNonBlank => {
                let line = self.buffer.line_of_offset(from);
                self.buffer.first_non_blank_character_on_line(line)
            }
            Motion::DocumentStart => 0,
            Motion::DocumentEnd => {
                if mode.is_insert() {
                    self.buffer.len()
                } else {
                    let line = self.buffer.last_line();
                    self.buffer.line_end_offset(line, false)
                }
            }
            Motion::ParagraphForward => {
                RopeText::move_n_paragraphs_forward(&self.buffer, from, count)
            }
            Motion::ParagraphBackward => {
                RopeText::move_n_paragraphs_backward(&self.buffer, from, count)
            }
            Motion::MatchPair => {
                let mut cursor = WordCursor::new(self.buffer.text(), from);
                cursor.match_pairs().unwrap_or(from)
            }
            Motion::Up | Motion::Down => unreachable!("vertical motions handled above"),
        }
    }

    pub(super) fn vertical_target(
        &mut self,
        motion: Motion,
        from: usize,
        count: usize,
        mode: Mode,
    ) -> usize {
        let line = self.buffer.line_of_offset(from);
        let last_line = self.buffer.last_line();
        let desired = match self.desired_column {
            Some(column) => column,
            None => {
                let column = self.grapheme_column(from);
                self.desired_column = Some(column);
                column
            }
        };
        let target_line = match motion {
            Motion::Up => line.saturating_sub(count),
            Motion::Down => line.saturating_add(count).min(last_line),
            _ => unreachable!("vertical_target called with non-vertical motion"),
        };
        if target_line == line {
            self.desired_column = Some(desired);
            return from;
        }
        self.offset_at_grapheme_column(target_line, desired, mode)
    }

    pub(super) fn grapheme_column(&self, offset: usize) -> usize {
        let line = self.buffer.line_of_offset(offset);
        let line_start = self.buffer.offset_of_line(line);
        let mut pos = line_start;
        let mut column = 0;
        while pos < offset {
            let next = self.buffer.next_grapheme_offset(pos, 1, offset);
            if next <= pos {
                break;
            }
            pos = next;
            column += 1;
        }
        column
    }

    pub(super) fn offset_at_grapheme_column(
        &self,
        line: usize,
        column: usize,
        mode: Mode,
    ) -> usize {
        let line_start = self.buffer.offset_of_line(line);
        let max = if mode.is_insert() {
            self.buffer.line_end_offset(line, true)
        } else {
            self.buffer.line_end_offset(line, false)
        };
        let mut pos = line_start;
        for _ in 0..column {
            if pos >= max {
                break;
            }
            let next = self.buffer.next_grapheme_offset(pos, 1, self.buffer.len());
            if next <= pos || next > max {
                break;
            }
            pos = next;
        }
        pos
    }

    pub(super) fn clamp_offset(&self, offset: usize) -> usize {
        let offset = offset.min(self.buffer.len());
        self.buffer
            .text()
            .at_or_prev_codepoint_boundary(offset)
            .unwrap_or(0)
    }

    pub(super) fn clamp_cursor_for_mode(&self, offset: usize, mode: Mode) -> usize {
        let offset = self.clamp_offset(offset);
        if mode.is_insert() || self.buffer.is_empty() {
            return offset;
        }
        let line = self.buffer.line_of_offset(offset);
        let max = self.buffer.line_end_offset(line, false);
        offset.min(max)
    }
}

impl fmt::Debug for Editor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Editor")
            .field("id", &self.id)
            .field("path", &self.path)
            .field("version", &self.version())
            .field("mode", &self.mode())
            .field("cursor", &self.cursor_offset())
            .field("dirty", &self.is_dirty())
            .finish()
    }
}

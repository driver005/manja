//! Type-only definitions shared across the application modules.

use abi::ManjaLanguageDescriptorV1;
use editor::{Motion, Rope, TextRange, VisualMode};
use gpui::{Entity, EntityInputHandler, FocusHandle, Pixels, ShapedLine};
use strum::{Display, EnumString, IntoStaticStr};

use crate::find::{FindResults, SelectionSnapshot};
use crate::highlight::TokenSpan;
use crate::keymap::BindingMode;
use crate::prompt::PromptBuffer;

#[cfg(test)]
#[path = "../tests/types.rs"]
mod tests;

/// Focus and entity registration used to install the IME/text input handler
/// while the editor surface paints.
pub struct EditorInput<V: EntityInputHandler + 'static> {
    /// Focused shell handle that receives text input.
    pub focus_handle: FocusHandle,
    /// Root shell entity implementing `EntityInputHandler`.
    pub view: Entity<V>,
}

impl<V: EntityInputHandler + 'static> EditorInput<V> {
    /// Creates the input registration for the focused shell entity.
    pub fn new(focus_handle: FocusHandle, view: Entity<V>) -> Self {
        Self { focus_handle, view }
    }

    /// Drops the focus handle and entity reference; no external resource is
    /// owned beyond those handles.
    #[allow(dead_code)]
    pub fn destroy(self) {
        let _ = self;
    }
}

/// One document edit in old/new byte coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SyntaxEdit {
    /// Version produced by this edit.
    pub version: u64,
    /// Start byte in the old document.
    pub start_byte: u64,
    /// End byte in the old document.
    pub old_end_byte: u64,
    /// End byte in the new document.
    pub new_end_byte: u64,
}

impl SyntaxEdit {
    /// Creates a safe edit delta.
    #[must_use]
    pub const fn new(version: u64, start_byte: u64, old_end_byte: u64, new_end_byte: u64) -> Self {
        Self {
            version,
            start_byte,
            old_end_byte,
            new_end_byte,
        }
    }

    /// Releases the edit; it is a plain value.
    #[allow(dead_code)]
    pub const fn destroy(self) {
        let _ = self;
    }
}

/// Owned semantic highlight span.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HighlightSpan {
    /// Inclusive start byte.
    pub start_byte: u64,
    /// Exclusive end byte.
    pub end_byte: u64,
    /// Semantic highlight identifier into the owning batch's names.
    pub highlight_id: u32,
    /// Reserved highlight flags.
    pub flags: u32,
}

impl HighlightSpan {
    /// Creates a semantic highlight span.
    #[must_use]
    pub const fn new(start_byte: u64, end_byte: u64, highlight_id: u32, flags: u32) -> Self {
        Self {
            start_byte,
            end_byte,
            highlight_id,
            flags,
        }
    }

    /// Releases the span; it is a plain value.
    #[allow(dead_code)]
    pub const fn destroy(self) {
        let _ = self;
    }
}

/// Resolved language match and the active descriptor catalog for a path.
pub(crate) struct LanguageResolution {
    /// Stable identifier of the matched language.
    pub(crate) id: String,
    /// Descriptor pointer of the matched primary language.
    pub(crate) primary: *const ManjaLanguageDescriptorV1,
    /// Valid active language descriptor pointers in registration order.
    pub(crate) languages: Vec<*const ManjaLanguageDescriptorV1>,
}

impl LanguageResolution {
    /// Creates a language resolution with its matched descriptor and catalog.
    pub(crate) fn new(
        id: String,
        primary: *const ManjaLanguageDescriptorV1,
        languages: Vec<*const ManjaLanguageDescriptorV1>,
    ) -> Self {
        Self {
            id,
            primary,
            languages,
        }
    }

    /// Releases the resolved identifier and descriptor pointer list.
    #[allow(dead_code)]
    pub(crate) fn destroy(mut self) {
        self.id.clear();
        self.languages.clear();
        self.primary = std::ptr::null();
    }
}

/// One logical line passed to the editor view for painting.
#[derive(Clone, Debug)]
pub struct RenderRow {
    /// Zero-based logical line number.
    pub line: usize,
    /// Line text without its line ending.
    pub text: String,
    /// Absolute byte offset of the line content start in the document.
    pub content_start: usize,
    /// Semantic highlight spans for this line, relative to the line text.
    pub spans: Vec<TokenSpan>,
}

impl RenderRow {
    /// Creates one render row from its document position, text, and spans.
    pub fn new(
        line: usize,
        text: impl Into<String>,
        content_start: usize,
        spans: Vec<TokenSpan>,
    ) -> Self {
        Self {
            line,
            text: text.into(),
            content_start,
            spans,
        }
    }

    /// Drops this render row; its fields need no explicit cleanup.
    #[allow(dead_code)]
    pub fn destroy(self) {
        let _ = self;
    }
}

/// Snapshot of everything the editor view needs to paint one frame.
#[derive(Clone, Debug)]
pub struct EditorRenderData {
    /// First visible logical line (top of the editor surface).
    pub scroll_top: usize,
    /// Logical line containing the active cursor.
    pub cursor_line: usize,
    /// Cursor byte column within its line content.
    pub cursor_byte_column: usize,
    /// Selection ranges to highlight (absolute document byte offsets).
    pub selection_ranges: Vec<TextRange>,
    /// Find/search match ranges to highlight (absolute document byte offsets).
    pub search_ranges: Vec<TextRange>,
    /// Visible lines plus overscan from `Editor::visible_lines`.
    pub rows: Vec<RenderRow>,
    /// Whether the editor owns keyboard focus (dims the caret when false).
    pub focused: bool,
}

impl EditorRenderData {
    /// Creates a render snapshot for one editor frame.
    pub fn new(
        scroll_top: usize,
        cursor_line: usize,
        cursor_byte_column: usize,
        selection_ranges: Vec<TextRange>,
        search_ranges: Vec<TextRange>,
        rows: Vec<RenderRow>,
        focused: bool,
    ) -> Self {
        Self {
            scroll_top,
            cursor_line,
            cursor_byte_column,
            selection_ranges,
            search_ranges,
            rows,
            focused,
        }
    }

    /// Drops this value-only render snapshot.
    #[allow(dead_code)]
    pub fn destroy(self) {
        let _ = self;
    }
}

pub(crate) struct PreparedEditor {
    pub(crate) rows: Vec<PreparedRow>,
    pub(crate) cursor_line: usize,
    pub(crate) focused: bool,
    pub(crate) content_left: Pixels,
    pub(crate) text_area_width: Pixels,
}

impl PreparedEditor {
    /// Creates a prepared frame from shaped rows and layout metrics.
    pub(crate) fn new(
        rows: Vec<PreparedRow>,
        cursor_line: usize,
        focused: bool,
        content_left: Pixels,
        text_area_width: Pixels,
    ) -> Self {
        Self {
            rows,
            cursor_line,
            focused,
            content_left,
            text_area_width,
        }
    }

    /// Drops the shaped rows and layout state for this prepared frame.
    #[allow(dead_code)]
    pub(crate) fn destroy(self) {
        let _ = self;
    }
}

pub(crate) struct PreparedRow {
    pub(crate) line: usize,
    pub(crate) y: Pixels,
    pub(crate) visible: bool,
    pub(crate) shaped: ShapedLine,
    pub(crate) gutter: ShapedLine,
    pub(crate) selections: Vec<(Pixels, Pixels)>,
    pub(crate) search_highlights: Vec<(Pixels, Pixels)>,
    pub(crate) caret_x: Option<Pixels>,
}

impl PreparedRow {
    /// Creates one shaped editor row with its layout and highlight geometry.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        line: usize,
        y: Pixels,
        visible: bool,
        shaped: ShapedLine,
        gutter: ShapedLine,
        selections: Vec<(Pixels, Pixels)>,
        search_highlights: Vec<(Pixels, Pixels)>,
        caret_x: Option<Pixels>,
    ) -> Self {
        Self {
            line,
            y,
            visible,
            shaped,
            gutter,
            selections,
            search_highlights,
            caret_x,
        }
    }

    /// Drops the shaped lines owned by this row.
    #[allow(dead_code)]
    pub(crate) fn destroy(self) {
        let _ = self;
    }
}

/// One entry in the configurable keymap table.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BindingSpec {
    /// Editing mode in which the chord applies.
    pub mode: BindingMode,
    /// Normalized chord string, for example `ctrl-shift-z` or `h`.
    pub chord: &'static str,
    /// Behavior dispatched when the chord matches.
    pub behavior: KeyBehavior,
}

impl BindingSpec {
    /// Creates a keymap table entry.
    #[allow(dead_code)]
    pub const fn new(mode: BindingMode, chord: &'static str, behavior: KeyBehavior) -> Self {
        Self {
            mode,
            chord,
            behavior,
        }
    }

    /// Drops this value-only binding entry.
    #[allow(dead_code)]
    pub const fn destroy(self) {
        let _ = self;
    }
}

pub(crate) struct FindSession {
    pub(crate) case_sensitive: bool,
    pub(crate) results: FindResults,
    pub(crate) prior_selection: SelectionSnapshot,
    pub(crate) applied_selection: bool,
}

impl FindSession {
    /// Creates active find state for a prompt.
    pub(crate) fn new(
        case_sensitive: bool,
        results: FindResults,
        prior_selection: SelectionSnapshot,
        applied_selection: bool,
    ) -> Self {
        Self {
            case_sensitive,
            results,
            prior_selection,
            applied_selection,
        }
    }

    /// Releases find results and the prior selection snapshot.
    #[allow(dead_code)]
    pub(crate) fn destroy(self) {
        let Self {
            case_sensitive: _,
            results,
            prior_selection,
            applied_selection: _,
        } = self;
        results.destroy();
        prior_selection.destroy();
    }
}

pub(crate) struct PromptSession {
    pub(crate) kind: PromptKind,
    pub(crate) buffer: PromptBuffer,
    pub(crate) find: Option<FindSession>,
}

impl PromptSession {
    /// Creates an active prompt session from its kind, buffer, and optional
    /// find state.
    pub(crate) fn new(kind: PromptKind, buffer: PromptBuffer, find: Option<FindSession>) -> Self {
        Self { kind, buffer, find }
    }

    /// Releases the prompt buffer and any find state owned by the session.
    pub(crate) fn destroy(self) {
        let Self {
            kind: _,
            buffer,
            find,
        } = self;
        buffer.destroy();
        if let Some(find) = find {
            find.destroy();
        }
    }
}

/// Commands accepted by the application shell.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShellCommand {
    /// Close the window and leave the application.
    Quit,
    /// Close the active window.
    CloseWindow,
    /// Placeholder for opening a new buffer.
    NewDocument,
    /// Placeholder for opening a file.
    OpenDocument,
    /// Placeholder for saving the active buffer.
    SaveDocument,
    /// Prompt for a path and save the active buffer to it.
    SaveDocumentAs,
    /// Open the keyboard-driven find prompt.
    FindInDocument,
    /// Toggle the (not yet implemented) command palette.
    ToggleCommandPalette,
    /// Fault-injection command. Handled as a clean quit, never a panic.
    Boom,
}

/// Side effect requested by applying a shell command.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShellEffect {
    /// Stay open; the status text may have changed.
    None,
    /// Close only the active window. The application exits if it was the last
    /// window.
    CloseWindow,
    /// Close the window and quit the application.
    Quit,
}

pub(crate) struct VersionedSnapshot {
    pub(crate) version: u64,
    pub(crate) rope: Rope,
}

impl VersionedSnapshot {
    /// Creates one immutable rope snapshot for `version`.
    pub(crate) fn new(version: u64, rope: Rope) -> Self {
        Self { version, rope }
    }

    /// Drops the owned rope clone.
    #[allow(dead_code)]
    pub(crate) fn destroy(self) {
        let Self { version: _, rope } = self;
        drop(rope);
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

impl CopyReport {
    /// Creates a copy report with the character count and fallback flag.
    pub const fn new(chars: usize, normal_line: bool) -> Self {
        Self { chars, normal_line }
    }

    /// Drops this value-only copy report.
    #[allow(dead_code)]
    pub const fn destroy(self) {
        let _ = self;
    }
}

/// Modifier state captured from a GPUI keystroke, independent of GPUI types.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct KeyModifiers {
    /// Control key.
    pub control: bool,
    /// Command/Windows/Super key.
    pub platform: bool,
    /// Alt/Option key.
    pub alt: bool,
    /// Shift key.
    pub shift: bool,
    /// Function key modifier.
    pub function: bool,
}

impl KeyModifiers {
    /// Creates modifier state with no modifiers pressed.
    #[allow(dead_code)]
    pub const fn new() -> Self {
        Self {
            control: false,
            platform: false,
            alt: false,
            shift: false,
            function: false,
        }
    }

    /// Drops this value-only modifier state.
    #[allow(dead_code)]
    pub const fn destroy(self) {
        let _ = self;
    }
}

/// Table-driven key behavior before mode-dependent resolution.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KeyBehavior {
    /// Leave insert/visual mode and return to normal mode.
    Escape,
    /// Insert a newline.
    InsertNewline,
    /// Insert a tab through the editor's tab behavior.
    InsertTab,
    /// Backspace in insert mode or delete the character under the cursor in normal mode.
    Backspace,
    /// Delete forward.
    DeleteForward,
    /// Delete the current selection.
    DeleteSelection,
    /// Move the cursor by a motion; visual mode always extends.
    Move(Motion),
    /// Enter insert mode at the cursor.
    InsertAtCursor,
    /// Enter insert mode after the cursor.
    AppendAfterCursor,
    /// Delete the character under the cursor in normal mode.
    DeleteUnderCursor,
    /// Enter visual mode with the given shape.
    EnterVisual(VisualMode),
    /// Undo the last edit group.
    Undo,
    /// Redo the next edit group.
    Redo,
    /// Save the current document through the editor path.
    Save,
    /// Paste clipboard text into the editor.
    Paste,
    /// Copy selected text (or the current line in normal mode).
    Copy,
    /// Cut selected text through `DeleteSelection`.
    Cut,
    /// Select the whole document.
    SelectAll,
    /// Scroll the viewport by roughly one page (`-1` up, `1` down).
    ScrollPage(i32),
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

/// Which keyboard workflow a prompt belongs to.
#[derive(Clone, Copy, Debug, Eq, PartialEq, IntoStaticStr)]
pub enum PromptKind {
    /// Incremental literal document search.
    #[strum(serialize = "Find")]
    Find,
    /// Prompt for a path passed to `Editor::save_to`.
    #[strum(serialize = "Save as")]
    SaveAs,
    /// Prompt for a path passed to `Editor::open_file`.
    #[strum(serialize = "Open")]
    Open,
}

/// Which shell exit path a smoke run should exercise.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Display, EnumString, IntoStaticStr)]
#[strum(ascii_case_insensitive)]
pub enum SmokeTrigger {
    /// Close the window after the requested number of frames.
    #[strum(serialize = "frames", serialize = "frame")]
    Frames,
    /// Dispatch the Escape-bound `Quit` action.
    #[strum(serialize = "escape")]
    Escape,
    /// Simulate a user closing the window.
    #[strum(serialize = "close")]
    Close,
    /// Dispatch the `boom` fault-injection command.
    #[strum(serialize = "boom")]
    Boom,
}

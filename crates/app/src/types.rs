//! Type-only definitions shared across the application modules.

use editor::{Motion, Rope, TextRange, VisualMode};
use gpui::{Entity, EntityInputHandler, FocusHandle, Pixels, ShapedLine};

use crate::editorview::RenderRow;
use crate::find::{FindResults, SelectionSnapshot};
use crate::keymap::BindingMode;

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

pub(crate) struct PreparedEditor {
    pub(crate) rows: Vec<PreparedRow>,
    pub(crate) cursor_line: usize,
    pub(crate) focused: bool,
    pub(crate) content_left: Pixels,
    pub(crate) text_area_width: Pixels,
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

pub(crate) struct FindSession {
    pub(crate) case_sensitive: bool,
    pub(crate) results: FindResults,
    pub(crate) prior_selection: SelectionSnapshot,
    pub(crate) applied_selection: bool,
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

/// Details of a successful copy operation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CopyReport {
    /// Number of copied characters.
    pub chars: usize,
    /// `true` when normal-mode current-line fallback was copied.
    pub normal_line: bool,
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

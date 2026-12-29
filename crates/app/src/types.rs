//! Type-only definitions shared across the application modules.

use editor::TextRange;
use gpui::{Entity, EntityInputHandler, FocusHandle, Pixels, ShapedLine};

use crate::editorview::RenderRow;
use crate::find::{FindResults, SelectionSnapshot};
use crate::keymap::{BindingMode, KeyBehavior};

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

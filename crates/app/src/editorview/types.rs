use editor::TextRange;
use gpui::{Entity, EntityInputHandler, FocusHandle, Pixels, ShapedLine};

use super::RenderRow;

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

pub(super) struct PreparedEditor {
    pub(super) rows: Vec<PreparedRow>,
    pub(super) cursor_line: usize,
    pub(super) focused: bool,
    pub(super) content_left: Pixels,
    pub(super) text_area_width: Pixels,
}

pub(super) struct PreparedRow {
    pub(super) line: usize,
    pub(super) y: Pixels,
    pub(super) visible: bool,
    pub(super) shaped: ShapedLine,
    pub(super) gutter: ShapedLine,
    pub(super) selections: Vec<(Pixels, Pixels)>,
    pub(super) search_highlights: Vec<(Pixels, Pixels)>,
    pub(super) caret_x: Option<Pixels>,
}

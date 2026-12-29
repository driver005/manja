use super::*;

pub(super) struct PreparedEditor {
    pub(super) rows: Vec<PreparedRow>,
    pub(super) cursor_line: usize,
    pub(super) focused: bool,
    pub(super) content_left: Pixels,
    pub(super) text_area_width: Pixels,
}

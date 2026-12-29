use super::*;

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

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

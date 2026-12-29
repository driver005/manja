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

    /// Releases the viewport request; it is a plain value.
    pub fn destroy(self) {
        let _ = self;
    }
}

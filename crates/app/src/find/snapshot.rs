use editor::{Editor, Mode, TextRange};

/// Snapshot of modal mode and selection so cancelling find restores exactly
/// what the user had before the search prompt opened.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SelectionSnapshot {
    mode: Mode,
    cursor: usize,
    anchor: Option<usize>,
    head: Option<usize>,
    ranges: Vec<TextRange>,
}

impl SelectionSnapshot {
    /// Creates a snapshot of the editor's current mode and selection state.
    pub fn new(editor: &Editor) -> Self {
        let info = editor.selection();
        let head = info.carets.first().copied().or(Some(info.cursor));
        Self {
            mode: info.mode,
            cursor: info.cursor,
            anchor: info.anchor,
            head,
            ranges: info.ranges,
        }
    }

    /// Captures the editor's current mode and selection state.
    pub fn capture(editor: &Editor) -> Self {
        Self::new(editor)
    }

    /// Drops this value snapshot; it owns no external resources.
    #[allow(dead_code)]
    pub fn destroy(self) {
        let _ = self;
    }

    /// Restores the captured mode, cursor, and selection to `editor`.
    pub fn restore(&self, editor: &mut Editor) {
        match self.mode {
            Mode::Normal => {
                editor.set_cursor(self.cursor);
                editor.set_mode(Mode::Normal);
            }
            Mode::Visual(kind) => {
                let anchor = self.anchor.unwrap_or(self.cursor);
                let head = self.head.unwrap_or(self.cursor);
                editor.select_with_mode(anchor, head, kind);
            }
            Mode::Insert => {
                // Move to the captured caret first so set_mode does not carry
                // stale visual head offsets into insert mode.
                editor.set_cursor(self.cursor);
                editor.set_mode(Mode::Insert);
                editor.set_cursor(self.cursor);
            }
        }
    }
}

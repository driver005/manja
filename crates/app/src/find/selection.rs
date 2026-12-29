use super::*;

/// Snapshot of modal mode and selection so cancelling find restores exactly
/// what the user had before the search prompt opened.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SelectionSnapshot {
    pub(super) mode: Mode,
    pub(super) cursor: usize,
    pub(super) anchor: Option<usize>,
    pub(super) head: Option<usize>,
    pub(super) ranges: Vec<TextRange>,
}

impl SelectionSnapshot {
    /// Captures the editor's current mode and selection state.
    pub fn capture(editor: &Editor) -> Self {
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

    /// Returns the captured editing mode.
    #[cfg(test)]
    pub fn mode(&self) -> Mode {
        self.mode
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

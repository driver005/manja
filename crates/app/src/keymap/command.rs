use editor::{Command, Editor, Mode, Motion};

/// Host-level action resolved from a key press.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppCommand {
    /// Execute a `editor` command.
    Editor(Command),
    /// Enter insert mode and move after the current cursor position.
    AppendAfterCursor,
    /// Read text from the clipboard and insert it.
    Paste,
    /// Copy selected text, or the current line in normal mode.
    Copy,
    /// Cut selected text.
    Cut,
    /// Save the current document.
    Save,
    /// Scroll the viewport by pages (`-1` up, `1` down).
    ScrollPage(i32),
}

impl AppCommand {
    /// Applies the editor-owned subset of an [`AppCommand`] to `editor`.
    ///
    /// Returns `false` for host commands (`Paste`, `Save`, `ScrollPage`) that need
    /// clipboard, filesystem, or viewport access. Shell and unit tests share this
    /// method so keymap transitions exercise the real editor.
    pub fn execute_on_editor(&self, editor: &mut Editor) -> bool {
        match self {
            AppCommand::Editor(command) => {
                editor.execute(command.clone());
                true
            }
            AppCommand::AppendAfterCursor => {
                editor.execute(Command::EnterMode(Mode::Insert));
                editor.execute(Command::Move {
                    motion: Motion::Right,
                    count: 1,
                    extend: false,
                });
                true
            }
            AppCommand::Paste
            | AppCommand::Copy
            | AppCommand::Cut
            | AppCommand::Save
            | AppCommand::ScrollPage(_) => false,
        }
    }
}

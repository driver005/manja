//! Pure command and state logic for the application shell.
//!
//! This module deliberately has no GPUI dependency. Every shell action and
//! future editor command is routed through [`ShellCommand`] and
//! [`ShellModel::apply`], which keeps command behavior unit-testable and gives
//! `manja-editor` / `manja-syntax` one place to plug in.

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

/// Observable shell state independent of GPUI.
#[derive(Debug)]
pub struct ShellModel {
    status: String,
    palette_visible: bool,
    command_count: u64,
}

impl Default for ShellModel {
    fn default() -> Self {
        Self::new()
    }
}

impl ShellModel {
    /// Create the initial ready state.
    pub fn new() -> Self {
        Self {
            status: String::from("Ready"),
            palette_visible: false,
            command_count: 0,
        }
    }

    /// Current status line text.
    pub fn status(&self) -> &str {
        &self.status
    }

    /// Whether the command palette placeholder is open.
    pub fn palette_visible(&self) -> bool {
        self.palette_visible
    }

    /// Number of commands applied since startup.
    #[allow(dead_code)]
    pub fn command_count(&self) -> u64 {
        self.command_count
    }

    /// Replace the status line text with a host-provided message.
    pub fn set_status(&mut self, status: impl Into<String>) {
        self.status = status.into();
    }

    /// Apply a command, update shell state, and return the requested effect.
    pub fn apply(&mut self, command: ShellCommand) -> ShellEffect {
        self.command_count = self.command_count.saturating_add(1);
        match command {
            ShellCommand::Quit => {
                self.status = String::from("Quitting");
                ShellEffect::Quit
            }
            ShellCommand::CloseWindow => {
                self.status = String::from("Closing window");
                ShellEffect::CloseWindow
            }
            ShellCommand::NewDocument => {
                self.status = String::from("New document requested (editor not attached)");
                ShellEffect::None
            }
            ShellCommand::OpenDocument => {
                self.status = String::from("Open document requested (editor not attached)");
                ShellEffect::None
            }
            ShellCommand::SaveDocument => {
                self.status = String::from("Save document requested (editor not attached)");
                ShellEffect::None
            }
            ShellCommand::SaveDocumentAs => {
                self.status = String::from("Save-as requested");
                ShellEffect::None
            }
            ShellCommand::FindInDocument => {
                self.status = String::from("Find requested");
                ShellEffect::None
            }
            ShellCommand::ToggleCommandPalette => {
                self.palette_visible = !self.palette_visible;
                self.status = if self.palette_visible {
                    String::from("Command palette opened (placeholder)")
                } else {
                    String::from("Command palette closed")
                };
                ShellEffect::None
            }
            ShellCommand::Boom => {
                self.status = String::from("Fault injection 'boom' handled; exiting without panic");
                ShellEffect::Quit
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_state_is_ready() {
        let model = ShellModel::new();
        assert_eq!(model.status(), "Ready");
        assert!(!model.palette_visible());
        assert_eq!(model.command_count(), 0);
    }

    #[test]
    fn quit_and_close_request_window_effects() {
        let mut model = ShellModel::new();
        assert_eq!(model.apply(ShellCommand::Quit), ShellEffect::Quit);
        assert_eq!(model.status(), "Quitting");
        assert_eq!(
            model.apply(ShellCommand::CloseWindow),
            ShellEffect::CloseWindow
        );
        assert_eq!(model.command_count(), 2);
    }

    #[test]
    fn document_commands_report_placeholder_status() {
        let mut model = ShellModel::new();
        for (command, expected) in [
            (
                ShellCommand::NewDocument,
                "New document requested (editor not attached)",
            ),
            (
                ShellCommand::OpenDocument,
                "Open document requested (editor not attached)",
            ),
            (
                ShellCommand::SaveDocument,
                "Save document requested (editor not attached)",
            ),
        ] {
            assert_eq!(model.apply(command), ShellEffect::None);
            assert_eq!(model.status(), expected);
        }
        assert_eq!(model.command_count(), 3);
    }

    #[test]
    fn palette_toggles() {
        let mut model = ShellModel::new();
        assert_eq!(
            model.apply(ShellCommand::ToggleCommandPalette),
            ShellEffect::None
        );
        assert!(model.palette_visible());
        assert_eq!(
            model.apply(ShellCommand::ToggleCommandPalette),
            ShellEffect::None
        );
        assert!(!model.palette_visible());
    }

    #[test]
    fn boom_exits_cleanly_without_panicking() {
        let mut model = ShellModel::new();
        assert_eq!(model.apply(ShellCommand::Boom), ShellEffect::Quit);
        assert!(model.status().contains("boom"));
        assert!(model.status().contains("without panic"));
    }
}

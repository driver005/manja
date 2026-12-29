//! Pure command and state logic for the application shell.
//!
//! This module deliberately has no GPUI dependency. Every shell action and
//! future editor command is routed through [`ShellCommand`] and
//! [`ShellModel::apply`], which keeps command behavior unit-testable and gives
//! `editor` / `syntax` one place to plug in.

pub use crate::types::{ShellCommand, ShellEffect};

#[cfg(test)]
#[path = "../tests/commands.rs"]
mod tests;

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

    /// Releases shell model state for explicit removal.
    #[allow(dead_code)]
    pub fn destroy(mut self) {
        self.status.clear();
        self.palette_visible = false;
        self.command_count = 0;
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

use super::*;

/// Result of executing a command or editing operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommandResult {
    /// `true` when the document text revision changed.
    pub changed: bool,
    /// Document version after the command.
    pub version: Version,
    /// Editing mode after the command.
    pub mode: Mode,
}

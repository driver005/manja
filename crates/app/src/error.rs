//! Error types for the Manja desktop app.

use std::fmt;

/// Error returned for malformed command-line options.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct OptionsError {
    message: String,
}

impl OptionsError {
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for OptionsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} (usage: manja --plugins <dir> [FILE])",
            self.message
        )
    }
}

impl std::error::Error for OptionsError {}

/// Error returned for an invalid smoke-test environment.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SmokeConfigError(pub(crate) String);

impl fmt::Display for SmokeConfigError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for SmokeConfigError {}

/// Failure reported by a clipboard backend.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ClipboardError {
    /// No clipboard backend/item is available.
    Unavailable,
    /// The platform clipboard operation failed.
    #[allow(dead_code)] // GPUI's clipboard API is infallible today; kept for future backends.
    Failed(String),
}

/// User-facing failure category for copy, cut, and paste.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ClipboardFailure {
    /// Nothing is selected (or no copyable line text exists).
    NoSelection,
    /// Clipboard is unavailable.
    Unavailable,
    /// Clipboard contains no text.
    NoText,
    /// Backend reported an I/O or platform error.
    Failed(String),
}

impl ClipboardFailure {
    pub(crate) fn from_error(error: ClipboardError) -> Self {
        match error {
            ClipboardError::Unavailable => Self::Unavailable,
            ClipboardError::Failed(message) => Self::Failed(message),
        }
    }
}

#[cfg(test)]
#[path = "../tests/error.rs"]
mod tests;

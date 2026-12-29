use std::fmt;

use wrapper::ManjaStatus;

/// Errors returned by the syntax stack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyntaxError {
    /// The requested language identifier was not registered by the host.
    UnknownLanguage(String),
    /// A host language descriptor had a malformed layout or string.
    InvalidDescriptor(String),
    /// A host language descriptor carried a different plugin ABI major
    /// version.
    DescriptorAbiMismatch {
        /// ABI major version expected by this plugin.
        expected: u32,
        /// ABI major version supplied by the descriptor.
        actual: u32,
    },
    /// The descriptor did not provide a usable grammar function.
    GrammarUnavailable {
        /// Language identifier.
        language: String,
        /// Why the grammar could not be loaded.
        message: String,
    },
    /// The loaded grammar reported an ABI version outside the range supported
    /// by the linked tree-sitter runtime.
    GrammarAbiMismatch {
        /// Language identifier.
        language: String,
        /// Minimum tree-sitter grammar ABI supported by this build.
        minimum: u32,
        /// Maximum tree-sitter grammar ABI supported by this build.
        maximum: u32,
        /// Grammar ABI version reported by the grammar.
        actual: u32,
    },
    /// A highlight, injection, local, or tags query failed to compile.
    Query {
        /// Language identifier.
        language: String,
        /// Query kind (`highlights`, `injections`, `locals`, or `tags`).
        kind: &'static str,
        /// Parser query error message.
        message: String,
    },
    /// A caller supplied a version that does not advance or does not match the
    /// session's current version.
    StaleVersion {
        /// Version currently held by the session.
        current: u64,
        /// Version supplied by the caller.
        requested: u64,
    },
    /// A text edit had invalid byte offsets, positions, or did not match the
    /// supplied text snapshot.
    InvalidEdit(String),
    /// A byte range was reversed or outside the text.
    InvalidRange {
        /// Requested start byte.
        start: usize,
        /// Requested end byte.
        end: usize,
        /// Length the range was validated against.
        len: usize,
    },
    /// The text snapshot length did not match the session or snapshot.
    TextLengthMismatch {
        /// Length expected from the versioned session state.
        expected: usize,
        /// Length of the supplied text snapshot.
        actual: usize,
    },
    /// Tree-sitter returned no tree (for example because parsing was
    /// cancelled).
    ParseFailed,
    /// `tree-sitter-highlight` reported an error.
    Highlight(String),
}

impl SyntaxError {
    /// Maps this error to the closest Manja plugin ABI status code.
    #[must_use]
    pub fn status_code(&self) -> i32 {
        match self {
            SyntaxError::UnknownLanguage(_) => ManjaStatus::NOT_FOUND,
            SyntaxError::InvalidDescriptor(_) => ManjaStatus::INVALID_ARGUMENT,
            SyntaxError::DescriptorAbiMismatch { .. } | SyntaxError::GrammarAbiMismatch { .. } => {
                ManjaStatus::ABI_MISMATCH
            }
            SyntaxError::GrammarUnavailable { .. }
            | SyntaxError::Query { .. }
            | SyntaxError::StaleVersion { .. }
            | SyntaxError::InvalidEdit(_)
            | SyntaxError::InvalidRange { .. }
            | SyntaxError::TextLengthMismatch { .. } => ManjaStatus::INVALID_ARGUMENT,
            SyntaxError::ParseFailed | SyntaxError::Highlight(_) => ManjaStatus::INTERNAL,
        }
    }
}

impl fmt::Display for SyntaxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SyntaxError::UnknownLanguage(language) => {
                write!(f, "unknown language: {language}")
            }
            SyntaxError::InvalidDescriptor(message) => {
                write!(f, "invalid language descriptor: {message}")
            }
            SyntaxError::DescriptorAbiMismatch { expected, actual } => write!(
                f,
                "language descriptor ABI mismatch: expected major {expected}, got {actual}"
            ),
            SyntaxError::GrammarUnavailable { language, message } => write!(
                f,
                "grammar for language `{language}` is unavailable: {message}"
            ),
            SyntaxError::GrammarAbiMismatch {
                language,
                minimum,
                maximum,
                actual,
            } => write!(
                f,
                "grammar for language `{language}` reports ABI {actual}, supported range is {minimum}..={maximum}"
            ),
            SyntaxError::Query {
                language,
                kind,
                message,
            } => write!(
                f,
                "{kind} query for language `{language}` failed to compile: {message}"
            ),
            SyntaxError::StaleVersion { current, requested } => write!(
                f,
                "stale version: session is at {current}, caller supplied {requested}"
            ),
            SyntaxError::InvalidEdit(reason) => write!(f, "invalid edit: {reason}"),
            SyntaxError::InvalidRange { start, end, len } => {
                write!(f, "invalid range {start}..{end} for text of length {len}")
            }
            SyntaxError::TextLengthMismatch { expected, actual } => write!(
                f,
                "text length mismatch: expected {expected} bytes, got {actual}"
            ),
            SyntaxError::ParseFailed => write!(f, "tree-sitter parse failed"),
            SyntaxError::Highlight(message) => write!(f, "highlighting failed: {message}"),
        }
    }
}

impl std::error::Error for SyntaxError {}

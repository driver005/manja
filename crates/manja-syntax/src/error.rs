use std::fmt;

/// Errors returned by the syntax stack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyntaxError {
    /// The requested language identifier is not in the built-in registry.
    UnknownLanguage(String),
    /// The language is known, but its grammar feature was disabled at build
    /// time.
    GrammarUnavailable {
        /// Language identifier.
        language: &'static str,
        /// Grammar key that is not compiled into this build.
        grammar: &'static str,
    },
    /// A bundled query failed to compile.
    Query {
        /// Language identifier.
        language: &'static str,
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

impl fmt::Display for SyntaxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SyntaxError::UnknownLanguage(language) => {
                write!(f, "unknown language: {language}")
            }
            SyntaxError::GrammarUnavailable { language, grammar } => write!(
                f,
                "grammar `{grammar}` for language `{language}` is not enabled in this build"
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

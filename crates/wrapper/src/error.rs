//! Error type for schema parsing, validation, generation, and checking.

use std::fmt;
use std::path::{Path, PathBuf};

/// Errors returned by the ABI generator library.
#[derive(Debug)]
pub enum GeneratorError {
    /// Schema syntax or semantic validation failed.
    Schema(String),
    /// Reading or writing a schema or generated file failed.
    Io { path: PathBuf, message: String },
    /// Output check or generation command failed.
    Output(String),
}

impl GeneratorError {
    /// Creates a schema validation error.
    #[must_use]
    pub fn schema(message: impl Into<String>) -> Self {
        Self::Schema(message.into())
    }

    /// Creates a file-system error for `path`.
    #[must_use]
    pub fn io(path: impl AsRef<Path>, error: &std::io::Error) -> Self {
        Self::Io {
            path: path.as_ref().to_path_buf(),
            message: error.to_string(),
        }
    }

    /// Creates a generic output error.
    #[must_use]
    pub fn output(message: impl Into<String>) -> Self {
        Self::Output(message.into())
    }
}

impl fmt::Display for GeneratorError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Schema(message) => write!(formatter, "schema error: {message}"),
            Self::Io { path, message } => {
                write!(formatter, "I/O error for {}: {message}", path.display())
            }
            Self::Output(message) => formatter.write_str(message),
        }
    }
}

impl std::error::Error for GeneratorError {}

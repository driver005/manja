//! Error types for the editing layer.

use std::fmt;
use std::io;
use std::path::PathBuf;

/// Errors returned by document file operations.
#[derive(Debug)]
pub enum EditorError {
    /// Reading a document file failed (missing file, permission error,
    /// invalid UTF-8, and so on).
    ReadFile {
        /// Path that was read.
        path: PathBuf,
        /// Underlying I/O error.
        source: io::Error,
    },
    /// Writing a document file failed.
    WriteFile {
        /// Path that was written.
        path: PathBuf,
        /// Underlying I/O error.
        source: io::Error,
    },
    /// Save was requested without a path and no path was supplied.
    NoPath,
}

impl EditorError {
    /// Returns the path associated with a file error, if any.
    pub fn path(&self) -> Option<&std::path::Path> {
        match self {
            Self::ReadFile { path, .. } | Self::WriteFile { path, .. } => Some(path),
            Self::NoPath => None,
        }
    }
}

impl fmt::Display for EditorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ReadFile { path, source } => {
                write!(f, "failed to read {}: {source}", path.display())
            }
            Self::WriteFile { path, source } => {
                write!(f, "failed to write {}: {source}", path.display())
            }
            Self::NoPath => f.write_str("document has no path; use save_to"),
        }
    }
}

impl std::error::Error for EditorError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::ReadFile { source, .. } | Self::WriteFile { source, .. } => Some(source),
            Self::NoPath => None,
        }
    }
}

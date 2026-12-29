//! Error types for the editing layer.

use std::fmt;
use std::io;
use std::path::PathBuf;

use crate::types::Version;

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

/// Error returned by [`Editor::edits_since`](crate::Editor::edits_since).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditDeltaError {
    /// The requested version is newer than the editor's current version.
    FutureVersion {
        /// Version requested by the caller.
        requested: Version,
        /// Current editor version.
        current: Version,
    },
    /// The requested version predates the retained edit-delta history.
    HistoryUnavailable {
        /// Version requested by the caller.
        requested: Version,
        /// Oldest version for which complete history is still retained.
        oldest_available: Version,
        /// Current editor version.
        current: Version,
    },
}

impl fmt::Display for EditDeltaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FutureVersion { requested, current } => write!(
                f,
                "requested version {requested} is newer than current version {current}"
            ),
            Self::HistoryUnavailable {
                requested,
                oldest_available,
                current,
            } => write!(
                f,
                "edit deltas since version {requested} are unavailable; history starts at \
                 version {oldest_available} (current {current}); take a fresh snapshot"
            ),
        }
    }
}

impl std::error::Error for EditDeltaError {}

/// Error returned when trying to apply a stale or invalid search match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StaleSearchMatch {
    /// Version the search match was computed at.
    pub match_version: Version,
    /// Current editor version.
    pub current_version: Version,
}

impl StaleSearchMatch {
    /// Creates a stale-match error.
    pub const fn new(match_version: Version, current_version: Version) -> Self {
        Self {
            match_version,
            current_version,
        }
    }

    /// Releases the error; it is a plain value.
    pub fn destroy(self) {
        let _ = self;
    }
}

impl fmt::Display for StaleSearchMatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "search match is stale: found at version {}, current version is {}",
            self.match_version, self.current_version
        )
    }
}

impl std::error::Error for StaleSearchMatch {}

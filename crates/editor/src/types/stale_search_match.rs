use super::*;

/// Error returned when trying to apply a stale or invalid search match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StaleSearchMatch {
    /// Version the search match was computed at.
    pub match_version: Version,
    /// Current editor version.
    pub current_version: Version,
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

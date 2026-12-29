use super::*;

/// One literal search match.
///
/// `range` is a byte range valid for the document at `version`. Byte offsets
/// become stale after any text edit; check [`SearchMatch::is_stale`] or use
/// [`Editor::select_search_match`](crate::Editor::select_search_match), which
/// rejects stale matches.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SearchMatch {
    /// Matched byte range in the document.
    pub range: TextRange,
    /// Position of `range.start` at `version`.
    pub start: TextPosition,
    /// Position of `range.end` at `version`.
    pub end: TextPosition,
    /// Document version this match was found in.
    pub version: Version,
}

impl SearchMatch {
    /// Creates a search match for a document version.
    pub const fn new(
        range: TextRange,
        start: TextPosition,
        end: TextPosition,
        version: Version,
    ) -> Self {
        Self {
            range,
            start,
            end,
            version,
        }
    }

    /// Releases the match; it is a plain value.
    pub fn destroy(self) {
        let _ = self;
    }

    /// Returns `true` when `current_version` differs from the match version.
    pub const fn is_stale(&self, current_version: Version) -> bool {
        self.version != current_version
    }
}

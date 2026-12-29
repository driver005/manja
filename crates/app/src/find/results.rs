use editor::TextRange;

use super::find_matches;

/// Ordered match list plus the active match cursor used by find next/previous.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct FindResults {
    matches: Vec<TextRange>,
    current: Option<usize>,
}

impl FindResults {
    /// Builds results for `query` against `text`.
    pub fn new(text: &str, query: &str, case_sensitive: bool) -> Self {
        let matches = find_matches(text, query, case_sensitive);
        let current = if matches.is_empty() { None } else { Some(0) };
        Self { matches, current }
    }

    /// Drops the match list; the value owns no external resources.
    #[allow(dead_code)]
    pub fn destroy(self) {
        let _ = self;
    }

    /// Creates empty results, used when the query is cleared.
    pub fn empty() -> Self {
        Self::default()
    }

    /// Returns all matches in document order.
    pub fn matches(&self) -> &[TextRange] {
        &self.matches
    }

    /// Returns the number of matches.
    pub fn len(&self) -> usize {
        self.matches.len()
    }

    /// Returns the one-based ordinal of the active match for status display.
    pub fn current_ordinal(&self) -> Option<usize> {
        self.current.map(|index| index + 1)
    }

    /// Returns the active match range, if any.
    pub fn current_range(&self) -> Option<TextRange> {
        self.current
            .and_then(|index| self.matches.get(index).copied())
    }

    /// Advances to the next match, wrapping to the first.
    pub fn next(&mut self) -> Option<TextRange> {
        if self.matches.is_empty() {
            self.current = None;
            return None;
        }
        let index = match self.current {
            Some(index) => (index + 1) % self.matches.len(),
            None => 0,
        };
        self.current = Some(index);
        self.matches.get(index).copied()
    }

    /// Moves to the previous match, wrapping to the last.
    pub fn previous(&mut self) -> Option<TextRange> {
        if self.matches.is_empty() {
            self.current = None;
            return None;
        }
        let index = match self.current {
            Some(index) => (index + self.matches.len() - 1) % self.matches.len(),
            None => self.matches.len() - 1,
        };
        self.current = Some(index);
        self.matches.get(index).copied()
    }
}

//! Pure find/search state and editor selection restoration.
//!
//! Search results are derived from the document text without changing the
//! editor version, so updating find state does not trigger syntax reparses.
//! Current-match selection is applied through the editor selection API and can
//! be restored to the exact pre-find state when find is cancelled.

use manja_editor::{Editor, Mode, TextRange, VisualMode};

/// Finds all non-overlapping literal matches of `query` in `text`.
///
/// An empty query returns no matches. Matching is case-sensitive unless
/// `case_sensitive` is `false`, in which case ASCII case is ignored.
pub fn find_matches(text: &str, query: &str, case_sensitive: bool) -> Vec<TextRange> {
    if query.is_empty() {
        return Vec::new();
    }
    if case_sensitive {
        return collect_matches(text, query);
    }
    let haystack = text.to_ascii_lowercase();
    let needle = query.to_ascii_lowercase();
    collect_matches(&haystack, &needle)
}

fn collect_matches(haystack: &str, needle: &str) -> Vec<TextRange> {
    let mut matches = Vec::new();
    let mut offset = 0usize;
    while offset <= haystack.len() {
        let Some(found) = haystack[offset..].find(needle) else {
            break;
        };
        let start = offset + found;
        let end = start + needle.len();
        matches.push(TextRange::new(start, end));
        offset = end;
    }
    matches
}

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

    /// Returns whether there are no matches.
    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.matches.is_empty()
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

/// Snapshot of modal mode and selection so cancelling find restores exactly
/// what the user had before the search prompt opened.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SelectionSnapshot {
    mode: Mode,
    cursor: usize,
    anchor: Option<usize>,
    head: Option<usize>,
    ranges: Vec<TextRange>,
}

impl SelectionSnapshot {
    /// Captures the editor's current mode and selection state.
    pub fn capture(editor: &Editor) -> Self {
        let info = editor.selection();
        let head = info.carets.first().copied().or(Some(info.cursor));
        Self {
            mode: info.mode,
            cursor: info.cursor,
            anchor: info.anchor,
            head,
            ranges: info.ranges,
        }
    }

    /// Returns the captured editing mode.
    #[cfg(test)]
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Restores the captured mode, cursor, and selection to `editor`.
    pub fn restore(&self, editor: &mut Editor) {
        match self.mode {
            Mode::Normal => {
                editor.set_cursor(self.cursor);
                editor.set_mode(Mode::Normal);
            }
            Mode::Visual(kind) => {
                let anchor = self.anchor.unwrap_or(self.cursor);
                let head = self.head.unwrap_or(self.cursor);
                editor.select_with_mode(anchor, head, kind);
            }
            Mode::Insert => {
                // Move to the captured caret first so set_mode does not carry
                // stale visual head offsets into insert mode.
                editor.set_cursor(self.cursor);
                editor.set_mode(Mode::Insert);
                editor.set_cursor(self.cursor);
            }
        }
    }
}

/// Visual selection head offset needed to select an exact byte range.
///
/// Visual mode includes the character at its head, so the head is the start of
/// the final character in the match rather than the exclusive end offset.
pub fn visual_head_for_range(editor: &Editor, range: TextRange) -> usize {
    let text = editor.text_in_range(range);
    let last = text
        .char_indices()
        .next_back()
        .map(|(index, _)| index)
        .unwrap_or(0);
    range.start.saturating_add(last)
}

/// Selects `range` as a character-wise visual selection and returns the
/// visual range that the editor should now report.
pub fn select_match(editor: &mut Editor, range: TextRange) -> TextRange {
    let head = visual_head_for_range(editor, range);
    editor.select_with_mode(range.start, head, VisualMode::Character);
    editor.selection().ranges.first().copied().unwrap_or(range)
}

#[cfg(test)]
mod tests {
    use super::*;
    use manja_editor::{Mode, SelectionInfo};

    #[test]
    fn find_matches_literals_with_offsets_and_case_option() {
        let text = "one two one ONE";
        assert_eq!(
            find_matches(text, "one", true),
            vec![TextRange::new(0, 3), TextRange::new(8, 11)]
        );
        assert_eq!(
            find_matches(text, "one", false),
            vec![
                TextRange::new(0, 3),
                TextRange::new(8, 11),
                TextRange::new(12, 15)
            ]
        );
        assert_eq!(find_matches("héllo héllo", "é", true).len(), 2);
    }

    #[test]
    fn find_results_next_previous_wrap() {
        let mut results = FindResults::new("a a a a", "a", true);
        assert_eq!(results.len(), 4);
        assert_eq!(results.current_ordinal(), Some(1));
        assert_eq!(results.current_range(), Some(TextRange::new(0, 1)));

        assert_eq!(results.next(), Some(TextRange::new(2, 3)));
        assert_eq!(results.current_ordinal(), Some(2));
        assert_eq!(results.next(), Some(TextRange::new(4, 5)));
        assert_eq!(results.next(), Some(TextRange::new(6, 7)));
        assert_eq!(results.next(), Some(TextRange::new(0, 1)), "wraps forward");
        assert_eq!(results.current_ordinal(), Some(1));
        assert_eq!(
            results.previous(),
            Some(TextRange::new(6, 7)),
            "wraps backward"
        );
        assert_eq!(results.current_ordinal(), Some(4));
    }

    #[test]
    fn empty_and_no_match_queries_clear_results() {
        let mut empty = FindResults::new("abc", "", true);
        assert!(empty.is_empty());
        assert_eq!(empty.current_range(), None);
        assert_eq!(empty.next(), None);
        assert_eq!(empty.previous(), None);

        let mut none = FindResults::new("abc", "zzz", true);
        assert!(none.is_empty());
        assert_eq!(none.current_ordinal(), None);
        assert_eq!(none.next(), None);
        assert_eq!(none.previous(), None);
    }

    #[test]
    fn selecting_match_is_exact_and_does_not_change_version() {
        let mut editor = Editor::new("alpha beta gamma");
        let version = editor.version();
        let range = TextRange::new(6, 10); // "beta"
        let selected = select_match(&mut editor, range);
        assert_eq!(selected, range);
        assert_eq!(editor.text_in_range(selected).as_ref(), "beta");
        assert_eq!(editor.selection().ranges, vec![range]);
        assert_eq!(
            editor.version(),
            version,
            "selection must not reparse syntax"
        );

        let mut unicode = Editor::new("é test");
        let range = TextRange::new(0, "é".len());
        let selected = select_match(&mut unicode, range);
        assert_eq!(selected, range);
        assert_eq!(unicode.text_in_range(selected).as_ref(), "é");
    }

    #[test]
    fn selection_snapshot_restores_normal_visual_and_insert_modes() {
        let mut editor = Editor::new("one two\nthree");
        editor.set_cursor(4);
        editor.set_mode(Mode::Insert);
        editor.set_cursor(4);
        let snapshot = SelectionSnapshot::capture(&editor);
        assert_eq!(snapshot.mode(), Mode::Insert);

        select_match(&mut editor, TextRange::new(0, 3));
        assert!(editor.mode().is_visual());
        snapshot.restore(&mut editor);
        assert_eq!(editor.mode(), Mode::Insert);
        assert_eq!(editor.cursor_offset(), 4);
        assert!(editor.selection().ranges.is_empty());

        editor.set_mode(Mode::Normal);
        editor.select_with_mode(0, 2, VisualMode::Character);
        let before = SelectionSnapshot::capture(&editor);
        let expected: SelectionInfo = editor.selection();
        select_match(&mut editor, TextRange::new(4, 7));
        assert_eq!(editor.selection().ranges, vec![TextRange::new(4, 7)]);
        before.restore(&mut editor);
        assert_eq!(editor.selection(), expected);
        assert_eq!(editor.version(), 0);
    }
}

//! Pure find/search state and editor selection restoration.
//!
//! Search results are derived from the document text without changing the
//! editor version, so updating find state does not trigger syntax reparses.
//! Current-match selection is applied through the editor selection API and can
//! be restored to the exact pre-find state when find is cancelled.

use editor::{Editor, TextRange, VisualMode};

mod results;
mod snapshot;

pub use results::FindResults;
pub use snapshot::SelectionSnapshot;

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
#[path = "../tests/find.rs"]
mod tests;

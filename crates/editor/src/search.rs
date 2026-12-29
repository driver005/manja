//! Streaming literal search over the authoritative rope.

use floem_editor_core::rope::Rope;

use crate::types::{SearchMatch, TextPosition, TextRange, Version};

mod matches;
mod pattern;
pub use matches::SearchMatches;

fn chars_match(a: char, b: char, case_sensitive: bool) -> bool {
    if a == b {
        return true;
    }
    if case_sensitive {
        return false;
    }
    a.to_lowercase().eq(b.to_lowercase())
}

fn position_at(rope: &Rope, offset: usize) -> TextPosition {
    let offset = offset.min(rope.len());
    let line = rope.line_of_offset(offset);
    let line_start = rope.offset_of_line(line);
    TextPosition {
        line,
        byte_column: offset.saturating_sub(line_start),
    }
}

pub(crate) fn make_match(rope: &Rope, start: usize, end: usize, version: Version) -> SearchMatch {
    SearchMatch {
        range: TextRange::new(start, end),
        start: position_at(rope, start),
        end: position_at(rope, end),
        version,
    }
}

//! Streaming literal search over the authoritative rope.

use std::collections::VecDeque;

use floem_editor_core::rope::Rope;

use crate::types::{SearchMatch, SearchOptions, TextPosition, TextRange, Version};

/// Lazy, non-overlapping iterator of literal matches over a rope.
///
/// The iterator scans rope chunks directly without materializing the document.
/// Matches are emitted left-to-right and never overlap: after a match the next
/// scan starts at the byte immediately after it. Empty queries yield no
/// matches.
pub struct SearchMatches<'a> {
    rope: &'a Rope,
    pattern: SearchPattern,
    version: Version,
    /// Byte offset where the next scan starts.
    position: usize,
    done: bool,
}

impl<'a> SearchMatches<'a> {
    pub(crate) fn new(
        rope: &'a Rope,
        query: &str,
        options: SearchOptions,
        version: Version,
    ) -> Self {
        Self::starting_at(rope, query, options, version, 0)
    }

    pub(crate) fn starting_at(
        rope: &'a Rope,
        query: &str,
        options: SearchOptions,
        version: Version,
        position: usize,
    ) -> Self {
        let pattern = SearchPattern::new(query, options.case_sensitive);
        let done = pattern.chars.is_empty() || position >= rope.len();
        Self {
            rope,
            pattern,
            version,
            position,
            done,
        }
    }

    /// Document version the matches are computed against.
    pub const fn version(&self) -> Version {
        self.version
    }
}

impl Iterator for SearchMatches<'_> {
    type Item = SearchMatch;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done {
            return None;
        }
        let len = self.rope.len();
        if self.position >= len {
            self.done = true;
            return None;
        }

        let pattern = &self.pattern;
        let m = pattern.chars.len();
        let mut matched = 0usize;
        let mut starts = VecDeque::with_capacity(m);
        let mut byte_offset = self.position;

        for chunk in self.rope.iter_chunks(self.position..len) {
            for ch in chunk.chars() {
                let char_start = byte_offset;
                byte_offset += ch.len_utf8();

                while matched > 0
                    && !chars_match(ch, pattern.chars[matched], pattern.case_sensitive)
                {
                    matched = pattern.prefix[matched - 1];
                }
                if chars_match(ch, pattern.chars[matched], pattern.case_sensitive) {
                    matched += 1;
                }

                starts.push_back(char_start);
                if starts.len() > m {
                    starts.pop_front();
                }

                if matched == m {
                    let start = *starts
                        .front()
                        .expect("matched pattern has at least one char");
                    let end = byte_offset;
                    self.position = end;
                    return Some(make_match(self.rope, start, end, self.version));
                }
            }
        }

        self.done = true;
        None
    }
}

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

pub(super) struct SearchPattern {
    pub(super) chars: Vec<char>,
    pub(super) case_sensitive: bool,
    pub(super) prefix: Vec<usize>,
}

impl SearchPattern {
    pub(super) fn new(query: &str, case_sensitive: bool) -> Self {
        let chars: Vec<char> = query.chars().collect();
        let mut prefix = vec![0; chars.len()];
        let mut matched = 0usize;
        for index in 1..chars.len() {
            while matched > 0 && !chars_match(chars[index], chars[matched], case_sensitive) {
                matched = prefix[matched - 1];
            }
            if chars_match(chars[index], chars[matched], case_sensitive) {
                matched += 1;
            }
            prefix[index] = matched;
        }
        Self {
            chars,
            case_sensitive,
            prefix,
        }
    }
}

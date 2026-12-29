//! Type-only definitions for highlight collection.

use super::*;

pub(super) struct InjectionJob {
    pub(super) language: String,
    pub(super) ranges: Vec<tree_sitter::Range>,
    pub(super) visible_range: Range<usize>,
}

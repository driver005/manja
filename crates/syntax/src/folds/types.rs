//! Type-only definitions for fold computation.

pub(super) struct ScannedLine {
    pub(super) start_byte: usize,
    pub(super) indent: usize,
    pub(super) blank: bool,
    pub(super) row: usize,
}

pub(super) struct OpenLine {
    pub(super) indent: usize,
    pub(super) row: usize,
    pub(super) start_byte: usize,
}

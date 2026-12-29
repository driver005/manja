//! Type-only definitions for the safe syntax wrapper.

/// Owned semantic highlight span.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HighlightSpan {
    pub start_byte: u64,
    pub end_byte: u64,
    pub highlight_id: u32,
    pub flags: u32,
}

use crate::source::QuerySource;

/// Static cell for immutable ABI descriptors whose raw pointers are only
/// read. The referenced strings and arrays live in static memory for the whole
/// process.
#[repr(transparent)]
pub(crate) struct SyncStatic<T>(pub(crate) T);

// SAFETY: Every stored descriptor is immutable and points only at immutable
// static data or C ABI function pointers. No interior mutability is exposed.
unsafe impl<T> Sync for SyncStatic<T> {}

/// Query sources associated with one language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuerySet {
    /// Syntax highlighting query.
    pub highlights: Option<QuerySource>,
    /// Language injection query.
    pub injections: Option<QuerySource>,
    /// Local variable / scope query.
    pub locals: Option<QuerySource>,
    /// Symbol tags query used for outline extraction.
    pub tags: Option<QuerySource>,
}

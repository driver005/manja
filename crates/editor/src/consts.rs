//! Crate-level constants for the editing layer.

/// Maximum number of retained delta records.
pub(crate) const MAX_RETAINED_DELTAS: usize = 512;
/// Soft budget for inserted bytes retained by the delta log.
pub(crate) const MAX_RETAINED_INSERTED_BYTES: usize = 4 * 1024 * 1024;

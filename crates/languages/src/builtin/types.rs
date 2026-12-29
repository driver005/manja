/// Static cell for immutable ABI descriptors whose raw pointers are only
/// read. The referenced strings and arrays live in static memory for the whole
/// process.
#[repr(transparent)]
pub(super) struct SyncStatic<T>(pub(super) T);

// SAFETY: Every stored descriptor is immutable and points only at immutable
// static data or C ABI function pointers. No interior mutability is exposed.
unsafe impl<T> Sync for SyncStatic<T> {}

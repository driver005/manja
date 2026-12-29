use super::*;

/// One FFI syntax session: engine state plus host binding and document
/// identity.
pub(crate) struct FfiSession {
    pub(super) session: SyntaxSession,
    pub(super) host: HostBinding,
    pub(super) document: u64,
    pub(super) dirty: bool,
}

impl FfiSession {
    /// Marks the session dirty after a fallback edit and records the target
    /// version/length so the next highlight reparses from the host document.
    pub(super) fn mark_dirty(&mut self, version: u64, expected_new_len: usize) -> i32 {
        self.session.mark_dirty(version, expected_new_len);
        self.dirty = true;
        ManjaStatus::OK
    }

    pub(super) fn lock(handle: &Arc<Mutex<Self>>) -> MutexGuard<'_, Self> {
        handle
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

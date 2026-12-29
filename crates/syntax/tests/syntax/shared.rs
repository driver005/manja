use super::*;

pub(super) struct MockShared {
    pub(super) state: Mutex<MockState>,
}

impl MockShared {
    pub(super) fn lock_state(&self) -> MutexGuard<'_, MockState> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

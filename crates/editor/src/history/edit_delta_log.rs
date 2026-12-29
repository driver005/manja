use super::*;

/// Bounded log of `EditDelta` records keyed by document version.
///
/// Entries are stored newest-last. Trimming always drops complete oldest
/// revision groups, so any request at or after [`EditDeltaLog::floor`] sees a
/// complete suffix of revisions.
#[derive(Default)]
pub(crate) struct EditDeltaLog {
    pub(super) entries: VecDeque<EditDelta>,
    pub(super) inserted_bytes: usize,
    pub(super) floor: Version,
}

impl EditDeltaLog {
    pub(crate) fn push_batch(&mut self, deltas: Vec<EditDelta>) {
        if deltas.is_empty() {
            return;
        }
        for delta in deltas {
            self.inserted_bytes = self.inserted_bytes.saturating_add(delta.inserted_len());
            self.entries.push_back(delta);
        }
        self.trim();
    }

    pub(super) fn trim(&mut self) {
        while self.entries.len() > MAX_RETAINED_DELTAS
            || self.inserted_bytes > MAX_RETAINED_INSERTED_BYTES
        {
            let Some(oldest_version) = self.entries.front().map(|delta| delta.version) else {
                break;
            };
            let newest_version = self.entries.back().map(|delta| delta.version);
            if newest_version == Some(oldest_version) {
                // Keep the newest revision complete even if a single command
                // produced more deltas than the history budget.
                break;
            }
            while let Some(front) = self.entries.front() {
                if front.version != oldest_version {
                    break;
                }
                let removed = front.inserted_len();
                self.entries.pop_front();
                self.inserted_bytes = self.inserted_bytes.saturating_sub(removed);
            }
            self.floor = oldest_version;
        }
    }

    pub(crate) fn edits_since(
        &self,
        from_version: Version,
        current: Version,
    ) -> Result<Vec<EditDelta>, EditDeltaError> {
        if from_version > current {
            return Err(EditDeltaError::FutureVersion {
                requested: from_version,
                current,
            });
        }
        if from_version < self.floor {
            return Err(EditDeltaError::HistoryUnavailable {
                requested: from_version,
                oldest_available: self.floor,
                current,
            });
        }
        Ok(self
            .entries
            .iter()
            .filter(|delta| delta.version > from_version)
            .cloned()
            .collect())
    }

    pub(crate) fn clear(&mut self, current: Version) {
        self.entries.clear();
        self.inserted_bytes = 0;
        self.floor = current;
    }
}

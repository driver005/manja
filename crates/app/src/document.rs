//! App-owned immutable document snapshots for the plugin runtime.
//!
//! The editor remains the sole authoritative owner of document text. This
//! provider stores cheap persistent `editor::Rope` clones keyed by
//! `(document id, version)` and serves byte-range reads to plugin host
//! callbacks, including syntax worker threads. It never stores full text
//! strings and keeps only a bounded number of recent versions per document.

use std::collections::{HashMap, VecDeque};
use std::sync::PoisonError;
use std::sync::{RwLock, RwLockReadGuard, RwLockWriteGuard};

use editor::{Editor, Rope};
use runtime::{DocumentServiceHandler, ManjaStatus};

use crate::consts::DEFAULT_MAX_VERSIONS_PER_DOCUMENT;
use crate::error::DocumentSnapshotError;
use crate::types::VersionedSnapshot;

#[cfg(test)]
#[path = "../tests/document.rs"]
mod tests;

/// Bounded, thread-safe snapshot store serving the app document service over
/// persistent editor rope clones.
pub struct AppDocumentProvider {
    snapshots: RwLock<HashMap<u64, VecDeque<VersionedSnapshot>>>,
    max_versions_per_document: usize,
}

impl Default for AppDocumentProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl AppDocumentProvider {
    /// Creates a provider retaining the latest eight versions per document.
    #[must_use]
    pub fn new() -> Self {
        Self::with_max_versions(DEFAULT_MAX_VERSIONS_PER_DOCUMENT)
    }

    /// Creates a provider retaining at most `max_versions` recent versions per
    /// document. Values below one are clamped to one so the latest snapshot is
    /// always readable.
    #[must_use]
    pub fn with_max_versions(max_versions: usize) -> Self {
        Self {
            snapshots: RwLock::new(HashMap::new()),
            max_versions_per_document: max_versions.max(1),
        }
    }

    /// Releases all retained document snapshots for explicit cleanup.
    #[allow(dead_code)]
    pub fn destroy(self) {
        self.write_snapshots().clear();
    }

    /// Publishes the editor's current immutable rope snapshot.
    ///
    /// Publishing an already-present version is a no-op. Older versions beyond
    /// the per-document bound are evicted oldest-first.
    pub fn publish_editor(&self, editor: &Editor) {
        self.publish(editor.id().get(), editor.version(), editor.rope());
    }

    /// Publishes one immutable rope snapshot for `(document, version)`.
    pub fn publish(&self, document: u64, version: u64, rope: &Rope) {
        let mut guard = self.write_snapshots();
        let versions = guard.entry(document).or_default();
        if versions.iter().any(|entry| entry.version == version) {
            return;
        }
        versions.push_back(VersionedSnapshot::new(version, rope.clone()));
        while versions.len() > self.max_versions_per_document {
            versions.pop_front();
        }
    }

    /// Removes every retained version for one document.
    pub fn remove_document(&self, document: u64) {
        self.write_snapshots().remove(&document);
    }

    /// Returns whether `(document, version)` is currently retained.
    #[must_use]
    pub fn contains(&self, document: u64, version: u64) -> bool {
        let guard = self.read_snapshots();
        guard
            .get(&document)
            .is_some_and(|versions| versions.iter().any(|entry| entry.version == version))
    }

    /// Returns the byte length of a retained snapshot.
    pub fn snapshot_len(&self, document: u64, version: u64) -> Result<u64, DocumentSnapshotError> {
        let rope = self.rope_for(document, version)?;
        u64::try_from(rope.len()).map_err(|_| DocumentSnapshotError::InvalidRange)
    }

    /// Copies bytes starting at `offset` into `buffer`.
    pub fn read(
        &self,
        document: u64,
        version: u64,
        offset: u64,
        buffer: &mut [u8],
    ) -> Result<usize, DocumentSnapshotError> {
        let rope = self.rope_for(document, version)?;
        let len = rope.len();
        let offset = usize::try_from(offset).map_err(|_| DocumentSnapshotError::InvalidRange)?;
        if offset > len {
            return Err(DocumentSnapshotError::InvalidRange);
        }
        if buffer.is_empty() || offset == len {
            return Ok(0);
        }
        let end = offset.saturating_add(buffer.len()).min(len);
        let aligned_start = rope
            .at_or_prev_codepoint_boundary(offset)
            .ok_or(DocumentSnapshotError::InvalidRange)?;
        let aligned_end = rope.at_or_next_codepoint_boundary(end).unwrap_or(len);
        let mut chunk_start = aligned_start;
        let mut written = 0usize;
        for chunk in rope.iter_chunks(aligned_start..aligned_end) {
            let chunk_end = chunk_start + chunk.len();
            let copy_start = offset.max(chunk_start);
            let copy_end = end.min(chunk_end);
            if copy_start < copy_end {
                let local_start = copy_start - chunk_start;
                let local_end = copy_end - chunk_start;
                let destination_start = written;
                let destination_end = destination_start + (local_end - local_start);
                buffer[destination_start..destination_end]
                    .copy_from_slice(&chunk.as_bytes()[local_start..local_end]);
                written = destination_end;
            }
            chunk_start = chunk_end;
        }
        if written != end - offset {
            return Err(DocumentSnapshotError::Failure(format!(
                "rope read produced {written} of {} requested bytes",
                end - offset
            )));
        }
        Ok(written)
    }

    fn read_snapshots(&self) -> RwLockReadGuard<'_, HashMap<u64, VecDeque<VersionedSnapshot>>> {
        self.snapshots
            .read()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn write_snapshots(&self) -> RwLockWriteGuard<'_, HashMap<u64, VecDeque<VersionedSnapshot>>> {
        self.snapshots
            .write()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn rope_for(&self, document: u64, version: u64) -> Result<Rope, DocumentSnapshotError> {
        let guard = self.read_snapshots();
        let versions = guard
            .get(&document)
            .ok_or(DocumentSnapshotError::DocumentNotFound)?;
        let snapshot = versions
            .iter()
            .find(|entry| entry.version == version)
            .ok_or(DocumentSnapshotError::VersionNotFound)?;
        // Persistent rope clone shares immutable tree structure; no text copy.
        Ok(snapshot.rope.clone())
    }
}

impl DocumentServiceHandler for AppDocumentProvider {
    fn length(&self, document: u64, version: u64, out_length: *mut u64) -> i32 {
        if out_length.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        match self.snapshot_len(document, version) {
            Ok(length) => {
                // SAFETY: out_length was checked non-null above.
                unsafe { out_length.write(length) };
                ManjaStatus::OK
            }
            Err(error) => error.status(),
        }
    }

    fn read(
        &self,
        document: u64,
        version: u64,
        offset: u64,
        buffer: *mut u8,
        capacity: usize,
        out_written: *mut usize,
    ) -> i32 {
        if out_written.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        if capacity > 0 && buffer.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        let destination: &mut [u8] = if capacity == 0 {
            &mut []
        } else {
            // SAFETY: buffer and capacity describe the caller's writable
            // output buffer for the duration of the call.
            unsafe { std::slice::from_raw_parts_mut(buffer, capacity) }
        };
        match self.read(document, version, offset, destination) {
            Ok(written) => {
                if written > capacity {
                    return ManjaStatus::INTERNAL;
                }
                // SAFETY: out_written was checked non-null above.
                unsafe { out_written.write(written) };
                ManjaStatus::OK
            }
            Err(error) => error.status(),
        }
    }
}

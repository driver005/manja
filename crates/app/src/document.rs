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
use runtime::{DocumentError, DocumentProvider};

/// Default number of recent versions retained per document.
pub const DEFAULT_MAX_VERSIONS_PER_DOCUMENT: usize = 8;

struct VersionedSnapshot {
    version: u64,
    rope: Rope,
}

/// Bounded, thread-safe snapshot store implementing the runtime document
/// provider contract over persistent editor rope clones.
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
        versions.push_back(VersionedSnapshot {
            version,
            rope: rope.clone(),
        });
        while versions.len() > self.max_versions_per_document {
            versions.pop_front();
        }
    }

    /// Removes every retained version for one document.
    pub fn remove_document(&self, document: u64) {
        self.write_snapshots().remove(&document);
    }

    /// Returns retained versions for one document oldest-first.
    #[cfg(test)]
    #[must_use]
    pub fn versions(&self, document: u64) -> Vec<u64> {
        let guard = self.read_snapshots();
        guard
            .get(&document)
            .map(|versions| versions.iter().map(|entry| entry.version).collect())
            .unwrap_or_default()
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
    pub fn snapshot_len(&self, document: u64, version: u64) -> Result<u64, DocumentError> {
        let rope = self.rope_for(document, version)?;
        u64::try_from(rope.len()).map_err(|_| DocumentError::InvalidRange)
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

    fn rope_for(&self, document: u64, version: u64) -> Result<Rope, DocumentError> {
        let guard = self.read_snapshots();
        let versions = guard
            .get(&document)
            .ok_or(DocumentError::DocumentNotFound)?;
        let snapshot = versions
            .iter()
            .find(|entry| entry.version == version)
            .ok_or(DocumentError::VersionNotFound)?;
        // Persistent rope clone shares immutable tree structure; no text copy.
        Ok(snapshot.rope.clone())
    }
}

impl DocumentProvider for AppDocumentProvider {
    fn length(&self, document: u64, version: u64) -> Result<u64, DocumentError> {
        self.snapshot_len(document, version)
    }

    fn read(
        &self,
        document: u64,
        version: u64,
        offset: u64,
        buffer: &mut [u8],
    ) -> Result<usize, DocumentError> {
        let rope = self.rope_for(document, version)?;
        let len = rope.len();
        let offset = usize::try_from(offset).map_err(|_| DocumentError::InvalidRange)?;
        if offset > len {
            return Err(DocumentError::InvalidRange);
        }
        if buffer.is_empty() || offset == len {
            return Ok(0);
        }
        let end = offset.saturating_add(buffer.len()).min(len);
        let aligned_start = rope
            .at_or_prev_codepoint_boundary(offset)
            .ok_or(DocumentError::InvalidRange)?;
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
            return Err(DocumentError::Failure(format!(
                "rope read produced {written} of {} requested bytes",
                end - offset
            )));
        }
        Ok(written)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::thread;

    use editor::{Editor, Mode};
    use runtime::DocumentProvider;

    use super::AppDocumentProvider;

    #[test]
    fn publishes_editor_snapshots_and_evicts_oldest_versions() {
        let provider = AppDocumentProvider::with_max_versions(4);
        let mut editor = Editor::new("first");
        provider.publish_editor(&editor);
        let document = editor.id().get();
        assert_eq!(provider.versions(document), vec![0]);
        assert_eq!(provider.length(document, 0).unwrap(), 5);

        editor.set_mode(Mode::Insert);
        for index in 1..=5_u64 {
            editor.insert_text("x");
            provider.publish_editor(&editor);
            assert_eq!(editor.version(), index);
        }

        assert_eq!(provider.versions(document), vec![2, 3, 4, 5]);
        assert_eq!(provider.versions(document).len(), 4);
        assert_eq!(
            provider.length(document, 0),
            Err(runtime::DocumentError::VersionNotFound)
        );
        assert_eq!(
            provider.length(document, 1),
            Err(runtime::DocumentError::VersionNotFound)
        );
        assert!(provider.contains(document, 2));
        assert!(provider.contains(document, 5));
        assert_eq!(provider.length(document, 5).unwrap(), 10);

        provider.remove_document(document);
        assert_eq!(
            provider.length(document, 4),
            Err(runtime::DocumentError::DocumentNotFound)
        );
    }

    #[test]
    fn streamed_single_byte_reads_reconstruct_exact_utf8_snapshot() {
        let provider = AppDocumentProvider::new();
        let editor = Editor::new("aé中b\nsecond 😀 line\n");
        provider.publish_editor(&editor);
        let document = editor.id().get();
        let version = editor.version();
        let expected = editor.text().into_bytes();
        assert_eq!(
            provider.length(document, version).unwrap(),
            expected.len() as u64
        );

        let mut reconstructed = Vec::new();
        let mut offset = 0_u64;
        let mut byte = [0_u8; 1];
        loop {
            let written = provider
                .read(document, version, offset, &mut byte)
                .expect("bounded read");
            if written == 0 {
                break;
            }
            reconstructed.extend_from_slice(&byte[..written]);
            offset += written as u64;
        }
        assert_eq!(reconstructed, expected);
        assert_eq!(provider.read(document, version, offset, &mut byte), Ok(0));
    }

    #[test]
    fn reads_arbitrary_mid_codepoint_ranges_and_reports_errors() {
        let provider = AppDocumentProvider::new();
        let editor = Editor::new("éx中y");
        provider.publish_editor(&editor);
        let document = editor.id().get();
        let version = editor.version();
        let expected = editor.text().into_bytes();

        for start in 0..=expected.len() {
            for length in [0_usize, 1, 2, 3, 64] {
                let mut buffer = vec![0_u8; length];
                let result = provider.read(document, version, start as u64, &mut buffer);
                if start == expected.len() {
                    assert_eq!(result, Ok(0));
                    continue;
                }
                let result = result.expect("valid bounded read");
                let end = (start + length).min(expected.len());
                assert_eq!(result, end - start);
                assert_eq!(&buffer[..result], &expected[start..end]);
            }
        }

        let mut buffer = [0_u8; 4];
        assert_eq!(
            provider.read(document, version, expected.len() as u64 + 1, &mut buffer),
            Err(runtime::DocumentError::InvalidRange)
        );
        assert_eq!(
            provider.read(document, version + 1, 0, &mut buffer),
            Err(runtime::DocumentError::VersionNotFound)
        );
        assert_eq!(
            provider.read(document + 1, version, 0, &mut buffer),
            Err(runtime::DocumentError::DocumentNotFound)
        );
    }

    #[test]
    fn concurrent_reads_share_immutable_snapshots() {
        let provider = Arc::new(AppDocumentProvider::new());
        let editor = Editor::new("shared immutable text\n");
        provider.publish_editor(&editor);
        let document = editor.id().get();
        let version = editor.version();
        let expected = Arc::new(editor.text().into_bytes());

        let mut workers = Vec::new();
        for _ in 0..4 {
            let provider = Arc::clone(&provider);
            let expected = Arc::clone(&expected);
            workers.push(thread::spawn(move || {
                let mut buffer = vec![0_u8; expected.len() + 8];
                let written = provider
                    .read(document, version, 0, &mut buffer)
                    .expect("worker read");
                assert_eq!(&buffer[..written], expected.as_slice());
            }));
        }
        for worker in workers {
            worker.join().expect("worker thread");
        }
    }
}

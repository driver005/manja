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

pub use app_document_provider::AppDocumentProvider;
mod app_document_provider;

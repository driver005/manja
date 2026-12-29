use std::sync::Arc;
use std::thread;

use editor::{Editor, Mode};
use runtime::{DocumentServiceHandler, ManjaStatus};

use super::AppDocumentProvider;
use crate::error::DocumentSnapshotError;

fn versions(provider: &AppDocumentProvider, document: u64, max: u64) -> Vec<u64> {
    (0..=max)
        .filter(|version| provider.contains(document, *version))
        .collect()
}

#[test]
fn publishes_editor_snapshots_and_evicts_oldest_versions() {
    let provider = AppDocumentProvider::with_max_versions(4);
    let mut editor = Editor::new("first");
    provider.publish_editor(&editor);
    let document = editor.id().get();
    assert_eq!(versions(&provider, document, 5), vec![0]);
    assert_eq!(provider.snapshot_len(document, 0).unwrap(), 5);

    editor.set_mode(Mode::Insert);
    for index in 1..=5_u64 {
        editor.insert_text("x");
        provider.publish_editor(&editor);
        assert_eq!(editor.version(), index);
    }

    assert_eq!(versions(&provider, document, 5), vec![2, 3, 4, 5]);
    assert_eq!(versions(&provider, document, 5).len(), 4);
    assert_eq!(
        provider.snapshot_len(document, 0),
        Err(DocumentSnapshotError::VersionNotFound)
    );
    assert_eq!(
        provider.snapshot_len(document, 1),
        Err(DocumentSnapshotError::VersionNotFound)
    );
    assert!(provider.contains(document, 2));
    assert!(provider.contains(document, 5));
    assert_eq!(provider.snapshot_len(document, 5).unwrap(), 10);

    provider.remove_document(document);
    assert_eq!(
        provider.snapshot_len(document, 4),
        Err(DocumentSnapshotError::DocumentNotFound)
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
        provider.snapshot_len(document, version).unwrap(),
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
        Err(DocumentSnapshotError::InvalidRange)
    );
    assert_eq!(
        provider.read(document, version + 1, 0, &mut buffer),
        Err(DocumentSnapshotError::VersionNotFound)
    );
    assert_eq!(
        provider.read(document + 1, version, 0, &mut buffer),
        Err(DocumentSnapshotError::DocumentNotFound)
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

#[test]
fn minimum_version_bound_and_duplicate_publish_are_noops() {
    let provider = AppDocumentProvider::with_max_versions(0);
    let first = editor::Rope::from("first");
    let second = editor::Rope::from("second");
    provider.publish(7, 0, &first);
    provider.publish(7, 0, &second);
    assert_eq!(provider.snapshot_len(7, 0).unwrap(), 5);
    assert_eq!(provider.read(7, 0, 0, &mut [0_u8; 16]).unwrap(), 5);
    let mut duplicate_buffer = [0_u8; 5];
    assert_eq!(provider.read(7, 0, 0, &mut duplicate_buffer).unwrap(), 5);
    assert_eq!(&duplicate_buffer, b"first");

    provider.publish(7, 1, &second);
    assert_eq!(versions(&provider, 7, 1), vec![1]);
    assert!(!provider.contains(7, 0));
    assert_eq!(provider.snapshot_len(7, 1).unwrap(), 6);

    provider.remove_document(999);
    assert!(!provider.contains(999, 0));
}

#[test]
fn document_service_handler_maps_statuses_and_writes_outputs() {
    let provider = AppDocumentProvider::new();
    let rope = editor::Rope::from("héllo");
    provider.publish(3, 1, &rope);

    let mut length = 0_u64;
    assert_eq!(
        DocumentServiceHandler::length(&provider, 3, 1, &mut length),
        ManjaStatus::OK
    );
    assert_eq!(length, 6);

    let mut bytes = [0_u8; 6];
    let mut written = 0_usize;
    assert_eq!(
        DocumentServiceHandler::read(&provider, 3, 1, 0, bytes.as_mut_ptr(), 6, &mut written),
        ManjaStatus::OK
    );
    assert_eq!(written, 6);
    assert_eq!(&bytes, b"h\xc3\xa9llo");

    assert_eq!(
        DocumentServiceHandler::length(&provider, 3, 1, std::ptr::null_mut()),
        ManjaStatus::INVALID_ARGUMENT
    );
    assert_eq!(
        DocumentServiceHandler::read(
            &provider,
            3,
            1,
            0,
            bytes.as_mut_ptr(),
            6,
            std::ptr::null_mut()
        ),
        ManjaStatus::INVALID_ARGUMENT
    );
    assert_eq!(
        DocumentServiceHandler::read(&provider, 3, 1, 0, std::ptr::null_mut(), 4, &mut written),
        ManjaStatus::INVALID_ARGUMENT
    );
    assert_eq!(
        DocumentServiceHandler::read(&provider, 3, 1, 7, bytes.as_mut_ptr(), 6, &mut written),
        ManjaStatus::INVALID_ARGUMENT
    );
    assert_eq!(
        DocumentServiceHandler::length(&provider, 3, 2, &mut length),
        ManjaStatus::NOT_FOUND
    );
    assert_eq!(
        DocumentServiceHandler::length(&provider, 4, 1, &mut length),
        ManjaStatus::NOT_FOUND
    );
    assert_eq!(
        DocumentServiceHandler::read(&provider, 3, 2, 0, bytes.as_mut_ptr(), 6, &mut written),
        ManjaStatus::NOT_FOUND
    );
    assert_eq!(
        DocumentServiceHandler::read(&provider, 3, 1, 0, std::ptr::null_mut(), 0, &mut written),
        ManjaStatus::OK
    );
    assert_eq!(written, 0);
}

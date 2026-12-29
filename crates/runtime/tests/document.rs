use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use runtime::{
    DocumentError, DocumentProvider, InMemoryDocumentProvider, PluginRuntime, RuntimeError,
};

struct CustomProvider {
    bytes: Vec<u8>,
    length_calls: AtomicUsize,
    read_calls: AtomicUsize,
}

impl CustomProvider {
    fn new(bytes: Vec<u8>) -> Self {
        Self {
            bytes,
            length_calls: AtomicUsize::new(0),
            read_calls: AtomicUsize::new(0),
        }
    }
}

impl DocumentProvider for CustomProvider {
    fn length(&self, document: u64, version: u64) -> Result<u64, DocumentError> {
        self.length_calls.fetch_add(1, Ordering::SeqCst);
        if document != 1 {
            return Err(DocumentError::DocumentNotFound);
        }
        if version != 1 {
            return Err(DocumentError::VersionNotFound);
        }
        Ok(self.bytes.len() as u64)
    }

    fn read(
        &self,
        document: u64,
        version: u64,
        offset: u64,
        buffer: &mut [u8],
    ) -> Result<usize, DocumentError> {
        self.read_calls.fetch_add(1, Ordering::SeqCst);
        if document != 1 {
            return Err(DocumentError::DocumentNotFound);
        }
        if version != 1 {
            return Err(DocumentError::VersionNotFound);
        }
        let offset = usize::try_from(offset).map_err(|_| DocumentError::InvalidRange)?;
        if offset > self.bytes.len() {
            return Err(DocumentError::InvalidRange);
        }
        let available = &self.bytes[offset..];
        let count = available.len().min(buffer.len());
        buffer[..count].copy_from_slice(&available[..count]);
        Ok(count)
    }
}

#[test]
fn in_memory_provider_length_read_bounds_and_errors() {
    let provider = InMemoryDocumentProvider::new();
    assert_eq!(provider.length(1, 1), Err(DocumentError::DocumentNotFound));
    provider.insert(1, 1, b"abcdef".to_vec());
    assert_eq!(provider.length(1, 1).expect("length"), 6);

    let mut buffer = [0_u8; 4];
    assert_eq!(provider.read(1, 1, 0, &mut buffer).expect("read"), 4);
    assert_eq!(&buffer, b"abcd");
    let mut buffer = [0_u8; 4];
    assert_eq!(provider.read(1, 1, 4, &mut buffer).expect("tail read"), 2);
    assert_eq!(&buffer[..2], b"ef");
    assert_eq!(provider.read(1, 1, 6, &mut buffer).expect("eof read"), 0);
    assert_eq!(
        provider.read(1, 1, 7, &mut buffer),
        Err(DocumentError::InvalidRange)
    );
    assert_eq!(
        provider.read(1, 1, u64::MAX, &mut buffer),
        Err(DocumentError::InvalidRange)
    );
    let mut empty = [];
    assert_eq!(provider.read(1, 1, 0, &mut empty).expect("empty buffer"), 0);
    assert_eq!(provider.length(2, 1), Err(DocumentError::DocumentNotFound));
    assert_eq!(provider.length(1, 9), Err(DocumentError::VersionNotFound));
    assert_eq!(
        provider.read(1, 9, 0, &mut buffer),
        Err(DocumentError::VersionNotFound)
    );
    assert_eq!(
        provider.read(2, 1, 0, &mut buffer),
        Err(DocumentError::DocumentNotFound)
    );
}

#[test]
fn in_memory_provider_versions_removal_and_clear() {
    let provider = InMemoryDocumentProvider::new();
    provider.insert(1, 1, b"one".to_vec());
    provider.insert(1, 2, b"two".to_vec());
    provider.insert(2, 1, b"other".to_vec());
    assert_eq!(provider.length(1, 1).expect("v1"), 3);
    assert_eq!(provider.length(1, 2).expect("v2"), 3);

    provider.insert(1, 1, b"replaced".to_vec());
    assert_eq!(provider.length(1, 1).expect("replaced"), 8);
    provider.remove_version(1, 1);
    assert_eq!(provider.length(1, 1), Err(DocumentError::VersionNotFound));
    assert_eq!(provider.length(1, 2).expect("v2 kept"), 3);
    assert_eq!(provider.length(2, 1).expect("other doc kept"), 5);

    provider.remove_version(1, 2);
    assert_eq!(provider.length(1, 2), Err(DocumentError::DocumentNotFound));
    provider.remove_version(99, 1);
    provider.remove_document(99);

    provider.remove_document(2);
    assert_eq!(provider.length(2, 1), Err(DocumentError::DocumentNotFound));

    provider.insert(3, 1, b"x".to_vec());
    provider.clear();
    assert_eq!(provider.length(3, 1), Err(DocumentError::DocumentNotFound));
}

#[test]
fn provider_trait_objects_and_runtime_registration() {
    let provider = Arc::new(CustomProvider::new(b"custom".to_vec()));
    let erased: Arc<dyn DocumentProvider> = provider.clone();
    assert_eq!(erased.length(1, 1).expect("length"), 6);
    let mut buffer = [0_u8; 6];
    assert_eq!(erased.read(1, 1, 0, &mut buffer).expect("read"), 6);
    assert_eq!(&buffer, b"custom");
    assert_eq!(provider.length_calls.load(Ordering::SeqCst), 1);
    assert_eq!(provider.read_calls.load(Ordering::SeqCst), 1);

    let mut runtime = PluginRuntime::with_document_provider(Arc::clone(&erased));
    assert_eq!(
        runtime.register_document(1, 2, b"x".to_vec()),
        Err(RuntimeError::InvalidState {
            message: "a custom document provider is installed".to_owned(),
        })
    );
    let replacement = Arc::new(CustomProvider::new(b"replace".to_vec()));
    runtime.set_document_provider(replacement.clone());
    let replacement_erased: Arc<dyn DocumentProvider> = replacement;
    runtime.register_document_provider(replacement_erased);

    let mut runtime = PluginRuntime::new();
    runtime
        .register_document(7, 1, b"abc".to_vec())
        .expect("register default");
    runtime
        .register_document(7, 2, b"abcd".to_vec())
        .expect("register second version");
}

//! Thread-safe document access for host callbacks and plugins.
//!
//! The runtime never owns a second copy of an editor document. It delegates
//! length and byte-range reads to a [`DocumentProvider`].

use std::collections::HashMap;
use std::sync::RwLock;

use crate::error::DocumentError;

/// Read-only view of document versions.
///
/// Implementations must be safe to call from multiple threads, including
/// syntax workers. Calls identify an immutable `(document, version)` pair.
/// `read` copies a prefix of the requested readable range into `buffer` and
/// returns the number of bytes copied; a short read at end-of-document is
/// valid. An offset past the end or an unknown document/version must return an
/// error rather than panicking.
pub trait DocumentProvider: Send + Sync {
    /// Returns the byte length of a document version.
    fn length(&self, document: u64, version: u64) -> Result<u64, DocumentError>;

    /// Copies bytes starting at `offset` into `buffer`, returning bytes written.
    fn read(
        &self,
        document: u64,
        version: u64,
        offset: u64,
        buffer: &mut [u8],
    ) -> Result<usize, DocumentError>;
}

/// In-memory provider used by tests and simple hosts.
#[derive(Debug, Default)]
pub struct InMemoryDocumentProvider {
    documents: RwLock<HashMap<u64, HashMap<u64, Vec<u8>>>>,
}

impl InMemoryDocumentProvider {
    /// Creates an empty provider.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Consumes the provider and releases all stored document versions.
    pub fn destroy(self) {
        self.clear();
    }

    /// Stores an immutable document version, replacing any existing version.
    pub fn insert(&self, document: u64, version: u64, bytes: impl Into<Vec<u8>>) {
        let mut guard = self
            .documents
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard
            .entry(document)
            .or_default()
            .insert(version, bytes.into());
    }

    /// Removes one document version.
    pub fn remove_version(&self, document: u64, version: u64) {
        let mut guard = self
            .documents
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(versions) = guard.get_mut(&document) {
            versions.remove(&version);
            if versions.is_empty() {
                guard.remove(&document);
            }
        }
    }

    /// Removes every version of one document.
    pub fn remove_document(&self, document: u64) {
        let mut guard = self
            .documents
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.remove(&document);
    }

    /// Removes all documents.
    pub fn clear(&self) {
        let mut guard = self
            .documents
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.clear();
    }
}

impl DocumentProvider for InMemoryDocumentProvider {
    fn length(&self, document: u64, version: u64) -> Result<u64, DocumentError> {
        let guard = self
            .documents
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let versions = guard
            .get(&document)
            .ok_or(DocumentError::DocumentNotFound)?;
        let bytes = versions
            .get(&version)
            .ok_or(DocumentError::VersionNotFound)?;
        Ok(bytes.len() as u64)
    }

    fn read(
        &self,
        document: u64,
        version: u64,
        offset: u64,
        buffer: &mut [u8],
    ) -> Result<usize, DocumentError> {
        let guard = self
            .documents
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let versions = guard
            .get(&document)
            .ok_or(DocumentError::DocumentNotFound)?;
        let bytes = versions
            .get(&version)
            .ok_or(DocumentError::VersionNotFound)?;
        let offset = usize::try_from(offset).map_err(|_| DocumentError::InvalidRange)?;
        if offset > bytes.len() {
            return Err(DocumentError::InvalidRange);
        }
        let available = &bytes[offset..];
        let count = available.len().min(buffer.len());
        buffer[..count].copy_from_slice(&available[..count]);
        Ok(count)
    }
}

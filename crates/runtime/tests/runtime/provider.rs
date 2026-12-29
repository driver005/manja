use super::*;

pub(super) struct CountingProvider {
    pub(super) inner: InMemoryDocumentProvider,
    pub(super) length_calls: AtomicI32,
    pub(super) read_calls: AtomicI32,
}

impl CountingProvider {
    pub(super) fn new() -> Self {
        Self {
            inner: InMemoryDocumentProvider::new(),
            length_calls: AtomicI32::new(0),
            read_calls: AtomicI32::new(0),
        }
    }
}

impl DocumentProvider for CountingProvider {
    fn length(&self, document: u64, version: u64) -> Result<u64, DocumentError> {
        self.length_calls.fetch_add(1, Ordering::SeqCst);
        self.inner.length(document, version)
    }

    fn read(
        &self,
        document: u64,
        version: u64,
        offset: u64,
        buffer: &mut [u8],
    ) -> Result<usize, DocumentError> {
        self.read_calls.fetch_add(1, Ordering::SeqCst);
        self.inner.read(document, version, offset, buffer)
    }
}

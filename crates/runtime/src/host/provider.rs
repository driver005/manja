use std::sync::Arc;

use crate::document::{DocumentProvider, InMemoryDocumentProvider};

/// Document provider slot: default in-memory storage or a host-supplied provider.
pub(crate) enum ProviderSlot {
    InMemory(Arc<InMemoryDocumentProvider>),
    Custom(Arc<dyn DocumentProvider>),
}

impl ProviderSlot {
    pub(super) fn provider(&self) -> Arc<dyn DocumentProvider> {
        match self {
            Self::InMemory(provider) => {
                let provider: Arc<dyn DocumentProvider> = provider.clone();
                provider
            }
            Self::Custom(provider) => Arc::clone(provider),
        }
    }

    pub(super) fn is_same_in_memory(&self, expected: &Arc<InMemoryDocumentProvider>) -> bool {
        match self {
            Self::InMemory(provider) => Arc::ptr_eq(provider, expected),
            Self::Custom(_) => false,
        }
    }
}

//! Host state, registries, and generated C ABI callback dispatch.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock, Weak};

use abi::{
    HostGlue, HostHandler, ManjaHostApiV1, ManjaLanguageDescriptorV1, ManjaStatus, ManjaString,
    ManjaSyntaxServiceV1,
};

use crate::abi::{AbiReader, SyntaxServiceReader};
use crate::document::{DocumentProvider, InMemoryDocumentProvider};
use crate::language::{LanguageInfo, LanguageRegistry, StoredLanguage};

/// One captured host log line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogEntry {
    pub level: i32,
    pub plugin_id: Option<String>,
    pub message: String,
}

/// Document provider slot: built-in in-memory storage or a host-supplied provider.
enum ProviderSlot {
    InMemory(Arc<InMemoryDocumentProvider>),
    Custom(Arc<dyn DocumentProvider>),
}

impl ProviderSlot {
    fn provider(&self) -> Arc<dyn DocumentProvider> {
        match self {
            Self::InMemory(provider) => {
                let provider: Arc<dyn DocumentProvider> = provider.clone();
                provider
            }
            Self::Custom(provider) => Arc::clone(provider),
        }
    }

    fn is_same_in_memory(&self, expected: &Arc<InMemoryDocumentProvider>) -> bool {
        match self {
            Self::InMemory(provider) => Arc::ptr_eq(provider, expected),
            Self::Custom(_) => false,
        }
    }
}

// SAFETY: HostContext only contains immutable metadata and a weak reference to
// the thread-safe shared state.

// SAFETY: plugins are required to make their syntax service callable from
// worker threads; the host API pointers are stable for the service lifetime.

#[cfg(test)]
mod tests;

pub(crate) use shared_host_state::SharedHostState;
mod shared_host_state;
pub(crate) use host_context::HostContext;
mod host_context;
pub(crate) use service_entry::ServiceEntry;
mod service_entry;

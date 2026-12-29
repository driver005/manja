//! Host state, registries, and generated C ABI callback dispatch.

mod context;
mod entry;
mod provider;
mod state;

pub use crate::types::LogEntry;
pub(crate) use context::HostContext;
pub(crate) use entry::ServiceEntry;
pub(super) use provider::ProviderSlot;
pub(crate) use state::SharedHostState;

#[cfg(test)]
#[path = "../tests/host.rs"]
mod tests;

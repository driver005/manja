//! Host state, registries, and generated C ABI callback dispatch.

mod api;
mod context;
mod document;
mod entry;
mod plugin;
mod state;

#[cfg(test)]
#[path = "../tests/host.rs"]
mod tests;

pub use crate::types::LogEntry;
pub use api::HostApi;
pub(crate) use context::HostContext;
pub(crate) use document::DocumentServiceEntry;
pub(crate) use entry::ServiceEntry;
pub use plugin::HostPlugin;
pub(crate) use state::SharedHostState;

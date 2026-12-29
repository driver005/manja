//! Type-only definitions for plugin state and descriptor storage.

use super::*;

pub(super) struct CoreState {
    pub(super) active_host: Option<HostBinding>,
    pub(super) sessions: HashMap<u64, Arc<Mutex<FfiSession>>>,
    pub(super) next_session: u64,
}

/// Wrapper making the immutable descriptor shareable as a static.
#[repr(transparent)]
pub(super) struct PluginDescriptorStorage(pub(super) ManjaPluginDescriptorV1);

unsafe impl Sync for PluginDescriptorStorage {}

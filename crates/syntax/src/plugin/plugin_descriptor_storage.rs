use super::*;

/// Wrapper making the immutable descriptor shareable as a static.
#[repr(transparent)]
pub(super) struct PluginDescriptorStorage(pub(super) ManjaPluginDescriptorV1);

unsafe impl Sync for PluginDescriptorStorage {}

use super::*;

pub(super) struct PluginRecord {
    pub(super) manifest: PluginManifest,
    pub(super) descriptor: ManjaPluginDescriptorV1,
    pub(super) host: Box<PluginHost>,
    pub(super) active: bool,
}

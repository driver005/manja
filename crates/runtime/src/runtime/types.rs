//! Type-only definitions for plugin runtime state.

use super::*;

/// Metadata about a registered plugin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginInfo {
    pub id: String,
    pub version: String,
    pub kind: PluginKind,
    pub activation: ActivationPolicy,
    pub active: bool,
    pub dependencies: Vec<String>,
    pub extensions: Vec<String>,
    pub entry: Option<std::path::PathBuf>,
}

pub(super) struct PluginHost {
    pub(super) _context: std::sync::Arc<HostContext>,
    pub(super) api: ManjaHostApiV1,
}

pub(super) struct PluginRecord {
    pub(super) manifest: PluginManifest,
    pub(super) descriptor: ManjaPluginDescriptorV1,
    pub(super) host: Box<PluginHost>,
    pub(super) active: bool,
}

//! Crate-wide type definitions.

use std::sync::Arc;

use abi::ManjaHostApiV1;
use serde::Deserialize;

use crate::error::RuntimeError;
use crate::host::{HostContext, HostPlugin};
use crate::loader::PluginLoader;
use crate::manifest::PluginManifest;

/// Cloneable handle to a registered service vtable.
pub type PluginService<S> = ::abi::PluginService<S, RuntimeError>;

/// One captured host log line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogEntry {
    pub level: i32,
    pub plugin_id: Option<String>,
    pub message: String,
}

impl LogEntry {
    /// Creates a captured host log line.
    pub fn new(level: i32, plugin_id: Option<String>, message: impl Into<String>) -> Self {
        Self {
            level,
            plugin_id,
            message: message.into(),
        }
    }

    /// Releases the log line's owned strings.
    pub fn destroy(mut self) {
        self.plugin_id = None;
        self.message.clear();
    }
}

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

impl PluginInfo {
    /// Creates plugin metadata with inactive defaults.
    pub fn new(
        id: impl Into<String>,
        version: impl Into<String>,
        kind: PluginKind,
        activation: ActivationPolicy,
    ) -> Self {
        Self {
            id: id.into(),
            version: version.into(),
            kind,
            activation,
            active: false,
            dependencies: Vec::new(),
            extensions: Vec::new(),
            entry: None,
        }
    }

    /// Consumes the metadata and releases its owned strings and path.
    pub fn destroy(mut self) {
        self.id.clear();
        self.version.clear();
        self.dependencies.clear();
        self.extensions.clear();
        self.entry = None;
    }
}

pub(crate) struct PluginHost {
    pub(crate) _context: std::sync::Arc<HostContext>,
    pub(crate) api: ManjaHostApiV1,
}

impl PluginHost {
    /// Creates the per-plugin host table owner.
    pub(crate) fn new(context: std::sync::Arc<HostContext>, api: ManjaHostApiV1) -> Self {
        Self {
            _context: context,
            api,
        }
    }

    /// Consumes the host table and releases its plugin context.
    pub(crate) fn destroy(self) {
        let Self { _context, api } = self;
        let _ = api;
        drop(_context);
    }
}

pub(crate) enum PluginSource {
    Dynamic(PluginLoader),
    Host(Arc<dyn HostPlugin>),
}

impl PluginSource {
    /// Releases either the dynamic library handle or the host plugin value.
    pub(crate) fn destroy(self) {
        match self {
            Self::Dynamic(loader) => loader.destroy(),
            Self::Host(plugin) => drop(plugin),
        }
    }
}

pub(crate) struct PluginRecord {
    pub(crate) manifest: PluginManifest,
    // Declared before `host` so unloading happens while the host table is alive.
    pub(crate) source: PluginSource,
    pub(crate) host: Box<PluginHost>,
    pub(crate) active: bool,
}

impl PluginRecord {
    /// Creates a loaded plugin record.
    pub(crate) fn new(
        manifest: PluginManifest,
        source: PluginSource,
        host: Box<PluginHost>,
        active: bool,
    ) -> Self {
        Self {
            manifest,
            source,
            host,
            active,
        }
    }

    /// Releases the plugin source, host table, and metadata in load order.
    pub(crate) fn destroy(self) {
        let Self {
            manifest,
            source,
            host,
            active,
        } = self;
        manifest.destroy();
        source.destroy();
        (*host).destroy();
        let _ = active;
    }
}

/// Declared plugin role.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, strum::Display, strum::EnumString, strum::IntoStaticStr,
)]
#[strum(serialize_all = "lowercase")]
pub enum PluginKind {
    Language,
    Syntax,
    Mixed,
    General,
    /// Supplies documents through the host document service.
    Document,
}

/// When the runtime should activate a loaded plugin.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, strum::Display, strum::EnumString, strum::IntoStaticStr,
)]
#[strum(serialize_all = "lowercase")]
pub enum ActivationPolicy {
    /// Activated by [`crate::PluginRuntime::activate_eager`].
    Eager,
    /// Kept inactive until an explicit activation request.
    Lazy,
    /// Kept inactive until an explicit activation request.
    Explicit,
}

/// Root `plugin.toml` document containing only the `[plugin]` table.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ManifestDocument {
    pub(crate) plugin: ManifestSection,
}

impl ManifestDocument {
    #[allow(dead_code)]
    pub(crate) fn new(plugin: ManifestSection) -> Self {
        Self { plugin }
    }

    #[allow(dead_code)]
    pub(crate) fn destroy(self) {
        self.plugin.destroy();
    }
}

/// Typed fields of the `[plugin]` table.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ManifestSection {
    pub(crate) id: String,
    pub(crate) version: String,
    pub(crate) api_version: String,
    pub(crate) kind: String,
    pub(crate) entry: String,
    #[serde(default)]
    pub(crate) activation: Option<String>,
    #[serde(default)]
    pub(crate) dependencies: Vec<String>,
    #[serde(default)]
    pub(crate) extensions: Vec<String>,
}

impl ManifestSection {
    #[allow(dead_code)]
    pub(crate) fn new(
        id: impl Into<String>,
        version: impl Into<String>,
        api_version: impl Into<String>,
        kind: impl Into<String>,
        entry: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            version: version.into(),
            api_version: api_version.into(),
            kind: kind.into(),
            entry: entry.into(),
            activation: None,
            dependencies: Vec::new(),
            extensions: Vec::new(),
        }
    }

    #[allow(dead_code)]
    pub(crate) fn destroy(mut self) {
        self.id.clear();
        self.version.clear();
        self.api_version.clear();
        self.kind.clear();
        self.entry.clear();
        self.activation = None;
        self.dependencies.clear();
        self.extensions.clear();
    }
}

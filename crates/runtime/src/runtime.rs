//! Plugin runtime: manifest loading, lifecycle, registries, and safe API.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use abi::{
    ManjaHostApiV1, ManjaPluginDescriptorFn, ManjaPluginDescriptorV1, ManjaStatus, PluginAbi,
};
use libloading::Library;

use crate::abi::PluginDescriptorValidator;
use crate::document::{DocumentProvider, InMemoryDocumentProvider};
use crate::error::RuntimeError;
use crate::host::{HostContext, LogEntry, SharedHostState};
use crate::language::LanguageInfo;
use crate::manifest::{ActivationPolicy, PluginKind, PluginManifest};
use crate::syntax::SyntaxService;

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

use descriptor_loader::DescriptorLoader;
mod descriptor_loader;
use plugin_host::PluginHost;
mod plugin_host;
use plugin_record::PluginRecord;
mod plugin_record;
pub use plugin_runtime::PluginRuntime;
mod plugin_runtime;

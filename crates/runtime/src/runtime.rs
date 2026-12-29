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

pub use types::PluginInfo;
mod types;
use types::{PluginHost, PluginRecord};

use loader::DescriptorLoader;
mod loader;
pub use plugin::PluginRuntime;
mod plugin;

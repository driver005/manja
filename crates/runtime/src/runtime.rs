//! Plugin runtime: manifest loading, lifecycle, registries, and safe API.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use abi::{ManjaHostApiV1, ManjaStatus};

use crate::document::{DocumentProvider, InMemoryDocumentProvider};
use crate::error::RuntimeError;
use crate::host::{HostContext, LogEntry, SharedHostState};
use crate::language::LanguageInfo;
use crate::manifest::{ActivationPolicy, PluginManifest};
use crate::syntax::SyntaxService;

pub use crate::types::PluginInfo;
use crate::types::{PluginHost, PluginRecord};

pub use plugin::PluginRuntime;
mod plugin;

//! Crate-wide type definitions.

use abi::{ManjaHostApiV1, ManjaPluginDescriptorV1};

use crate::host::HostContext;
use crate::manifest::{ActivationPolicy, PluginKind, PluginManifest};
use crate::runtime::PluginLibrary;

/// One captured host log line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogEntry {
    pub level: i32,
    pub plugin_id: Option<String>,
    pub message: String,
}

/// Validated plugin descriptor with host-owned metadata.
pub(crate) struct CopiedPluginDescriptor {
    pub(crate) descriptor: ManjaPluginDescriptorV1,
    pub(crate) id: String,
    pub(crate) version: String,
}

/// Validated language metadata plus grammar callback.
pub(crate) struct ValidatedLanguage {
    pub(crate) info: crate::language::LanguageInfo,
    pub(crate) get_grammar: Option<unsafe extern "C" fn() -> *const std::ffi::c_void>,
}

/// One bracket pair in a language description.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BracketPairInfo {
    pub open: String,
    pub close: String,
}

/// Safe, owned language metadata snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LanguageInfo {
    pub id: String,
    pub display_name: String,
    pub extensions: Vec<String>,
    pub filenames: Vec<String>,
    pub line_comment: String,
    pub block_comment_start: String,
    pub block_comment_end: String,
    pub brackets: Vec<BracketPairInfo>,
    pub highlights_query: String,
    pub injections_query: String,
    pub locals_query: String,
    pub tags_query: String,
    pub grammar_abi_version: u32,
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

pub(crate) struct PluginHost {
    pub(crate) _context: std::sync::Arc<HostContext>,
    pub(crate) api: ManjaHostApiV1,
}

pub(crate) struct PluginRecord {
    pub(crate) manifest: PluginManifest,
    pub(crate) descriptor: ManjaPluginDescriptorV1,
    // Declared before `host` so unloading happens while the host table is alive.
    pub(crate) _library: PluginLibrary,
    pub(crate) host: Box<PluginHost>,
    pub(crate) active: bool,
}

/// Owned semantic highlight span.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HighlightSpan {
    pub start_byte: u64,
    pub end_byte: u64,
    pub highlight_id: u32,
    pub flags: u32,
}

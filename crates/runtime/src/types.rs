//! Crate-wide type definitions.

use abi::{ManjaHostApiV1, ManjaPluginDescriptorV1};

use crate::host::HostContext;
use crate::loader::PluginLoader;
use crate::manifest::{ActivationPolicy, PluginKind, PluginManifest};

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

/// Validated plugin descriptor with host-owned metadata.
pub(crate) struct CopiedPluginDescriptor {
    pub(crate) descriptor: ManjaPluginDescriptorV1,
    pub(crate) id: String,
    pub(crate) version: String,
}

impl CopiedPluginDescriptor {
    /// Creates a copied descriptor with host-owned metadata.
    pub(crate) fn new(descriptor: ManjaPluginDescriptorV1, id: String, version: String) -> Self {
        Self {
            descriptor,
            id,
            version,
        }
    }

    /// Releases copied descriptor metadata.
    pub(crate) fn destroy(self) {
        let Self {
            descriptor,
            mut id,
            mut version,
        } = self;
        id.clear();
        version.clear();
        let _ = descriptor;
    }
}

/// Validated language metadata plus grammar callback.
pub(crate) struct ValidatedLanguage {
    pub(crate) info: crate::language::LanguageInfo,
    pub(crate) get_grammar: Option<unsafe extern "C" fn() -> *const std::ffi::c_void>,
}

impl ValidatedLanguage {
    /// Creates validated language metadata and optional grammar callback.
    pub(crate) fn new(
        info: crate::language::LanguageInfo,
        get_grammar: Option<unsafe extern "C" fn() -> *const std::ffi::c_void>,
    ) -> Self {
        Self { info, get_grammar }
    }

    /// Consumes the validated metadata and releases owned language details.
    #[allow(dead_code)]
    pub(crate) fn destroy(self) {
        let Self { info, get_grammar } = self;
        info.destroy();
        let _ = get_grammar;
    }
}

/// One bracket pair in a language description.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BracketPairInfo {
    pub open: String,
    pub close: String,
}

impl BracketPairInfo {
    /// Creates a bracket pair.
    pub fn new(open: impl Into<String>, close: impl Into<String>) -> Self {
        Self {
            open: open.into(),
            close: close.into(),
        }
    }

    /// Releases the bracket pair's strings.
    pub fn destroy(mut self) {
        self.open.clear();
        self.close.clear();
    }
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

impl LanguageInfo {
    /// Creates language metadata with empty optional fields.
    pub fn new(
        id: impl Into<String>,
        display_name: impl Into<String>,
        grammar_abi_version: u32,
    ) -> Self {
        Self {
            id: id.into(),
            display_name: display_name.into(),
            extensions: Vec::new(),
            filenames: Vec::new(),
            line_comment: String::new(),
            block_comment_start: String::new(),
            block_comment_end: String::new(),
            brackets: Vec::new(),
            highlights_query: String::new(),
            injections_query: String::new(),
            locals_query: String::new(),
            tags_query: String::new(),
            grammar_abi_version,
        }
    }

    /// Consumes the metadata and releases its owned strings and brackets.
    pub fn destroy(mut self) {
        self.id.clear();
        self.display_name.clear();
        self.extensions.clear();
        self.filenames.clear();
        self.line_comment.clear();
        self.block_comment_start.clear();
        self.block_comment_end.clear();
        self.brackets.clear();
        self.highlights_query.clear();
        self.injections_query.clear();
        self.locals_query.clear();
        self.tags_query.clear();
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

pub(crate) struct PluginRecord {
    pub(crate) manifest: PluginManifest,
    // Declared before `host` so unloading happens while the host table is alive.
    pub(crate) loader: PluginLoader,
    pub(crate) host: Box<PluginHost>,
    pub(crate) active: bool,
}

impl PluginRecord {
    /// Creates a loaded plugin record.
    pub(crate) fn new(
        manifest: PluginManifest,
        loader: PluginLoader,
        host: Box<PluginHost>,
        active: bool,
    ) -> Self {
        Self {
            manifest,
            loader,
            host,
            active,
        }
    }

    /// Releases the plugin loader, host table, and metadata in load order.
    pub(crate) fn destroy(self) {
        let Self {
            manifest,
            loader,
            host,
            active,
        } = self;
        manifest.destroy();
        loader.destroy();
        (*host).destroy();
        let _ = active;
    }
}

/// One document edit in old/new byte coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SyntaxEdit {
    /// Version produced by this edit.
    pub version: u64,
    /// Start byte in the old document.
    pub start_byte: u64,
    /// End byte in the old document.
    pub old_end_byte: u64,
    /// End byte in the new document.
    pub new_end_byte: u64,
}

impl SyntaxEdit {
    /// Creates a safe edit delta.
    #[must_use]
    pub const fn new(version: u64, start_byte: u64, old_end_byte: u64, new_end_byte: u64) -> Self {
        Self {
            version,
            start_byte,
            old_end_byte,
            new_end_byte,
        }
    }

    /// Releases the edit; it is a plain value.
    pub fn destroy(self) {
        let _ = self;
    }
}

/// Owned semantic highlight span.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HighlightSpan {
    pub start_byte: u64,
    pub end_byte: u64,
    pub highlight_id: u32,
    pub flags: u32,
}

impl HighlightSpan {
    /// Creates a semantic highlight span.
    pub const fn new(start_byte: u64, end_byte: u64, highlight_id: u32, flags: u32) -> Self {
        Self {
            start_byte,
            end_byte,
            highlight_id,
            flags,
        }
    }

    /// Releases the span; it is a plain value.
    pub fn destroy(self) {
        let _ = self;
    }
}

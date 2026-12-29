//! C ABI plugin runtime for Manja.
//!
//! The runtime discovers and validates plugin manifests, loads dynamic
//! libraries with `libloading`, hosts in-process plugins through the same
//! lifecycle, owns language and service registries, and exposes a safe Rust
//! API to the application. Plugin libraries are never unloaded.

mod consts;
mod error;
mod host;
mod language;
mod loader;
mod manifest;
mod runtime;
mod syntax;
mod types;

pub use ::abi::{
    BracketPairInfo, DocumentService, DocumentServiceGlue, DocumentServiceHandler,
    ManjaDocumentServiceV1, ManjaHostApiV1, ManjaPluginDescriptorV1, ManjaStatus, ManjaString,
    PluginDescriptor,
};
pub use error::RuntimeError;
pub use host::{HostApi, HostPlugin, LogEntry};
pub use manifest::{ActivationPolicy, PluginKind, PluginManifest};
pub use runtime::PluginRuntime;
pub use syntax::{HighlightBatch, SyntaxService, SyntaxSession};
pub use types::{HighlightSpan, LanguageInfo, PluginInfo, SyntaxEdit};

/// Grammar ABI versions accepted by the runtime (tree-sitter 0.25 range).
#[derive(Default)]
pub struct GrammarAbi;

impl GrammarAbi {
    /// Creates the grammar ABI helper.
    pub const fn new() -> Self {
        Self
    }

    /// Releases the helper; it holds no resources.
    pub fn destroy(self) {
        let _ = self;
    }

    /// Returns whether a declared grammar ABI version is accepted.
    #[must_use]
    pub fn supports(version: u32) -> bool {
        (Self::MIN..=Self::MAX).contains(&version)
    }
}

//! C ABI plugin runtime for Manja.
//!
//! The runtime discovers and validates plugin manifests, loads dynamic
//! libraries with `libloading`, validates descriptors, drives plugin
//! lifecycle, owns language and syntax-service registries, and exposes a safe
//! Rust API to the application. Plugin libraries are never unloaded.

mod abi;
mod document;
mod error;
mod host;
mod language;
mod manifest;
mod runtime;
mod syntax;

pub use document::{DocumentProvider, InMemoryDocumentProvider};
pub use error::{DocumentError, RuntimeError};
pub use host::LogEntry;
pub use language::{BracketPairInfo, LanguageInfo};
pub use manifest::{ActivationPolicy, PluginKind, PluginManifest};
pub use runtime::{PluginInfo, PluginRuntime};
pub use syntax::{HighlightBatch, HighlightSpan, SyntaxEdit, SyntaxService, SyntaxSession};
pub use wrapper::ManjaPluginDescriptorV1;

/// Grammar ABI versions accepted by the runtime (tree-sitter 0.25 range).
pub struct GrammarAbi;

impl GrammarAbi {
    /// Oldest tree-sitter grammar ABI accepted by this host.
    pub const MIN: u32 = 13;
    /// Newest tree-sitter grammar ABI accepted by this host.
    pub const MAX: u32 = wrapper::PluginAbi::GRAMMAR_ABI_VERSION;

    /// Returns whether a declared grammar ABI version is accepted.
    #[must_use]
    pub fn supports(version: u32) -> bool {
        (Self::MIN..=Self::MAX).contains(&version)
    }
}

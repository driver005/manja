//! C ABI plugin runtime for Manja.
//!
//! The runtime discovers and validates plugin manifests, loads dynamic
//! libraries with `libloading`, validates descriptors, drives plugin
//! lifecycle, owns language and syntax-service registries, and exposes a safe
//! Rust API to the application. Plugin libraries are never unloaded.

mod abi;
mod consts;
mod document;
mod error;
mod host;
mod language;
mod manifest;
mod runtime;
mod syntax;

pub use ::abi::ManjaPluginDescriptorV1;
pub use document::{DocumentProvider, InMemoryDocumentProvider};
pub use error::{DocumentError, RuntimeError};
pub use host::LogEntry;
pub use language::{BracketPairInfo, LanguageInfo};
pub use manifest::{ActivationPolicy, PluginKind, PluginManifest};
pub use runtime::{PluginInfo, PluginRuntime};
pub use syntax::{HighlightBatch, HighlightSpan, SyntaxEdit, SyntaxService, SyntaxSession};

/// Grammar ABI versions accepted by the runtime (tree-sitter 0.25 range).
pub struct GrammarAbi;

impl GrammarAbi {
    /// Returns whether a declared grammar ABI version is accepted.
    #[must_use]
    pub fn supports(version: u32) -> bool {
        (Self::MIN..=Self::MAX).contains(&version)
    }
}

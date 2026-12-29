//! Incremental tree-sitter syntax plugin and pure-Rust engine.
//!
//! `syntax` builds as both an `rlib` and a C ABI `cdylib` plugin with ID
//! `syntax.tree-sitter`. The plugin exports
//! [`manja_plugin_descriptor_v1`] and implements the
//! `ManjaSyntaxServiceV1` contract from `include/manja/plugin.h`.
//!
//! Language data comes only from the host: `create_session` resolves the
//! requested language through `host->find_language`, validates the descriptor
//! grammar ABI, compiles the host-supplied highlight/injection queries, and
//! parses document text read through `host->document_length` /
//! `host->document_read`. The plugin never keeps a second authoritative copy of
//! document text and never imports the `languages` crate or a static language
//! registry.
//!
//! # FFI lifecycle
//!
//! 1. The host calls the exported descriptor's `activate(host)`.
//! 2. Activation validates and stores the host API table and registers the
//!    syntax service vtable through `host->register_syntax_service`.
//! 3. The host calls `create_session`, `apply_edit`, `highlight`, and
//!    `destroy_session` from any thread. Session state is guarded by a
//!    thread-safe table and every entry point catches panics.
//! 4. `deactivate()` clears all sessions and service state.
//!
//! # Edit fallback
//!
//! `apply_edit` applies an incremental tree-sitter edit when both the old and
//! new document versions are readable through the host document callbacks. If
//! either version is not readable, the session is marked dirty, records the
//! target version and expected length, and reparses from host text on the next
//! `highlight` call.
//!
//! # Pure-Rust API
//!
//! [`SyntaxSession`], [`SyntaxService`], [`SyntaxSnapshot`], and
//! [`HighlightSet`] remain available for tests and embedded use. They accept a
//! host-compatible [`wrapper::ManjaLanguageDescriptorV1`] and any
//! [`TextSnapshot`] (`str`, `String`, `floem_rope::Rope`, or the host-backed
//! document view used by the FFI service).

mod edit;
mod error;
mod folds;
mod highlight;
mod host;
mod plugin;
mod runtime;
mod session;
mod snapshot;
mod text;

use wrapper::ManjaPluginDescriptorV1;

pub use edit::{ByteEdit, TextEdit};
pub use error::SyntaxError;
pub use plugin::SyntaxPlugin;
pub use session::{SyntaxService, SyntaxSession};
pub use snapshot::{
    FoldRegion, HighlightId, HighlightSet, HighlightSpan, OutlineItem, SnapshotOptions,
    SyntaxSnapshot,
};
pub use text::{LineColumn, TextSnapshot};

/// Exported C ABI plugin entry point returning the static `syntax.tree-sitter`
/// descriptor.
#[unsafe(no_mangle)]
pub extern "C" fn manja_plugin_descriptor_v1() -> *const ManjaPluginDescriptorV1 {
    SyntaxPlugin::descriptor()
}

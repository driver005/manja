//! Plugin-runtime syntax highlighting for the GPUI editor view.
//!
//! [`SyntaxHighlighter`] owns a [`runtime::PluginRuntime`] initialized from the
//! user-supplied plugin directory, plus an [`AppDocumentProvider`] that serves
//! immutable editor rope snapshots to the syntax plugin through the runtime
//! host callbacks. It turns the visible-range runtime
//! [`runtime::HighlightBatch`] into semantic [`TokenSpan`] values for each
//! rendered line. Theme colors stay in [`crate::editorview`].
//!
//! Sessions are created with the runtime [`runtime::SyntaxService`]. When a
//! document version changes, the highlighter applies one incremental
//! [`runtime::SyntaxEdit`] only for a single safe edit delta reported by the
//! editor edit log and only when the old snapshot is still retained; every
//! other revision (multiple deltas, multi-version jump, missing history, or a
//! plugin error) reopens the session at the current version. Highlight work
//! remains synchronous on the UI thread for now and is requested only for the
//! visible byte range.

mod class;
mod core;
mod provider;
mod span;

pub use class::TokenClass;
pub use core::SyntaxHighlighter;
pub use provider::HighlightProvider;
pub use span::TokenSpan;

#[cfg(test)]
#[path = "../tests/highlight.rs"]
mod tests;

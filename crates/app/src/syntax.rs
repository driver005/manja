//! App-owned syntax service wrappers.
//!
//! These types adapt generated `abi::SyntaxCall`/`abi::SyntaxReply` values and
//! the generic runtime `PluginService<abi::SyntaxService>` handle into safe
//! app-level sessions, highlight batches, and collectors. The runtime owns only
//! the generic service registry and lifecycle; the app owns the syntax
//! request/reply plumbing and fallback behavior.

mod batch;
mod collector;
mod session;

pub(crate) use batch::HighlightBatch;
pub(crate) use collector::HighlightCollector;
pub(crate) use session::SyntaxSession;

#[cfg(test)]
#[path = "../tests/syntax.rs"]
mod tests;

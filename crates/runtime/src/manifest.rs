//! `plugin.toml` manifest parsing and validation.
//!
//! Only the `[plugin]` table is accepted. Parsing is deliberately dependency
//! free and never loads code.

mod ids;
mod parser;
mod plugin;
mod version;

pub use crate::types::ActivationPolicy;
pub(crate) use crate::types::ManifestValue;
pub use crate::types::PluginKind;
pub(crate) use ids::PluginIds;
pub use plugin::PluginManifest;

#[cfg(test)]
#[path = "../tests/parser.rs"]
mod tests;

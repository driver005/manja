//! `plugin.toml` manifest parsing and validation.
//!
//! Only the `[plugin]` table is accepted. Parsing is typed through serde and
//! never loads code.

mod ids;
mod plugin;
mod version;

pub use crate::types::ActivationPolicy;
pub use crate::types::PluginKind;
pub(crate) use ids::PluginIds;
pub use plugin::PluginManifest;

#[cfg(test)]
#[path = "../tests/version.rs"]
mod tests;

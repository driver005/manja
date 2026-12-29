//! `plugin.toml` manifest parsing and validation.
//!
//! Only the `[plugin]` table is accepted. Parsing is deliberately dependency
//! free and never loads code.

mod ids;
mod kind;
mod parser;
mod plugin;
mod policy;
mod value;
mod version;

pub(crate) use ids::PluginIds;
pub use kind::PluginKind;
pub use plugin::PluginManifest;
pub use policy::ActivationPolicy;
pub(crate) use value::ManifestValue;

#[cfg(test)]
#[path = "../tests/parser.rs"]
mod tests;

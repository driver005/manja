//! Dynamic language plugin `language.markdown_inline` for Manja.
//!
//! The crate builds as an `rlib` for tests and as a `cdylib` exporting the
//! canonical C ABI symbol `manja_plugin_descriptor_v1`. Activating the plugin
//! registers its immutable static language descriptor through
//! `ManjaHostApiV1::register_language`; `get_grammar` returns the official
//! `TSLanguage*` pointer from the pinned grammar crate.

mod consts;
mod factory;
mod grammar;
mod plugin;
mod source;
mod spec;
mod types;

#[cfg(test)]
#[path = "../tests/support.rs"]
mod support;
#[cfg(test)]
#[path = "../tests/consts.rs"]
mod testconsts;
#[cfg(test)]
#[path = "../tests/factory.rs"]
mod testfactory;
#[cfg(test)]
#[path = "../tests/grammar.rs"]
mod testgrammar;
#[cfg(test)]
#[path = "../tests/plugin.rs"]
mod testplugin;
#[cfg(test)]
#[path = "../tests/source.rs"]
mod testsource;
#[cfg(test)]
#[path = "../tests/spec.rs"]
mod testspec;
#[cfg(test)]
#[path = "../tests/types.rs"]
mod testtypes;

pub use plugin::LanguagePlugin;
pub use source::QuerySource;
pub use types::QuerySet;

abi::export_plugin_descriptor!(LanguagePlugin::descriptor);

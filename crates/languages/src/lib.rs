//! FFI plugin descriptors and bundled query assets for Manja's built-in
//! languages.
//!
//! Each built-in language is described by a static
//! [`ManjaPluginDescriptorV1`](abi::ManjaPluginDescriptorV1) with plugin ID
//! `language.<id>`. Activating a plugin registers its static
//! [`ManjaLanguageDescriptorV1`](abi::ManjaLanguageDescriptorV1) through
//! the host's `register_language` callback. Grammar callbacks return the
//! official `tree-sitter-*` language pointers for the pinned grammar crates.
//!
//! Query files under `assets/queries/` are byte-for-byte copies of the
//! upstream files listed in `UPSTREAM.md` and keep their MIT notices under
//! `assets/licenses/`. Rust-side provenance lives in [`QuerySource`] and
//! [`QuerySet`].
//!
//! `markdown_inline` is an injection-only language. It has a plugin and
//! descriptor so the host can look it up by ID, but no extensions or file
//! names and is excluded from [`BuiltinLanguagePlugins::user_languages`]. The
//! C ABI has no hidden flag; detection must index only extensions/filenames
//! and user-facing pickers should use the user-selectable list or
//! [`BuiltinLanguagePlugins::is_hidden`].

mod builtin;
mod consts;
mod definition;
mod grammar;

pub use builtin::{BuiltinLanguagePlugins, BuiltinLanguageRegistry};
pub use definition::{QuerySet, QuerySource};

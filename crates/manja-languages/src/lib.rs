//! Data-only language definitions and bundled query assets for Manja.
//!
//! This crate contains no editor, UI, or tree-sitter runtime dependencies. It
//! describes built-in languages (identifiers, file associations, comment
//! tokens, bracket pairs, and query sources with provenance) and exposes a
//! lookup registry. Grammar handles live in `manja-syntax`, which maps each
//! definition's [`LanguageDefinition::grammar`] key to an official
//! `tree-sitter-*` grammar crate.
//!
//! Query files under `assets/queries/` are byte-for-byte copies of the
//! upstream files listed in `UPSTREAM.md` and keep their MIT notices under
//! `assets/licenses/`.

mod builtin;
mod definition;

pub use builtin::{BUILTIN_DEFINITIONS, builtin_registry, detect_language, find_definition};
pub use definition::{BracketPair, LanguageDefinition, LanguageRegistry, QuerySet, QuerySource};

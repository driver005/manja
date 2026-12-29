//! Crate-level constants for the `rustlang` language plugin.

use std::ffi::c_void;

use abi::{ManjaBracketPairV1, ManjaString};

use crate::grammar::GrammarCallbacks;
use crate::source::QuerySource;
use crate::types::QuerySet;

pub(crate) const PLUGIN_VERSION: &str = env!("CARGO_PKG_VERSION");
pub(crate) const PLUGIN_ID: &str = "language.rust";
pub(crate) const LANGUAGE_ID: &str = "rust";
pub(crate) const DISPLAY_NAME: &str = "Rust";

pub(crate) const UPSTREAM_REPOSITORY: &str = "https://github.com/tree-sitter/tree-sitter-rust";
pub(crate) const UPSTREAM_VERSION: &str = "tree-sitter-rust 0.24.2";
pub(crate) const UPSTREAM_COMMIT: &str = "e2bee853694a1d3e0f6ef308fe3674542fec95d7";
pub(crate) const LICENSE_FILE: &str = "assets/licenses/rust.LICENSE";

pub(crate) const EXTENSIONS: &[ManjaString] = &[ManjaString::from_bytes(b"rs")];
pub(crate) const FILENAMES: &[ManjaString] = &[];
pub(crate) const LINE_COMMENT: Option<&str> = Some("//");
pub(crate) const BLOCK_COMMENT: Option<(&str, &str)> = Some(("/*", "*/"));
pub(crate) const BRACKETS: &[ManjaBracketPairV1] = &[
    ManjaBracketPairV1 {
        open: ManjaString::from_bytes(b"("),
        close: ManjaString::from_bytes(b")"),
    },
    ManjaBracketPairV1 {
        open: ManjaString::from_bytes(b"["),
        close: ManjaString::from_bytes(b"]"),
    },
    ManjaBracketPairV1 {
        open: ManjaString::from_bytes(b"{"),
        close: ManjaString::from_bytes(b"}"),
    },
];

pub(crate) const QUERIES: QuerySet = QuerySet {
    highlights: Some(QuerySource::mit(
        include_str!("../assets/queries/highlights.scm"),
        UPSTREAM_REPOSITORY,
        UPSTREAM_VERSION,
        UPSTREAM_COMMIT,
        "queries/highlights.scm",
        LICENSE_FILE,
    )),
    injections: Some(QuerySource::mit(
        include_str!("../assets/queries/injections.scm"),
        UPSTREAM_REPOSITORY,
        UPSTREAM_VERSION,
        UPSTREAM_COMMIT,
        "queries/injections.scm",
        LICENSE_FILE,
    )),
    locals: None,
    tags: Some(QuerySource::mit(
        include_str!("../assets/queries/tags.scm"),
        UPSTREAM_REPOSITORY,
        UPSTREAM_VERSION,
        UPSTREAM_COMMIT,
        "queries/tags.scm",
        LICENSE_FILE,
    )),
};

pub(crate) const GRAMMAR: unsafe extern "C" fn() -> *const c_void = GrammarCallbacks::grammar;

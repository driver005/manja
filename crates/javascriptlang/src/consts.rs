//! Crate-level constants for the `javascriptlang` language plugin.

use std::ffi::c_void;

use abi::{ManjaBracketPairV1, ManjaString};

use crate::grammar::GrammarCallbacks;
use crate::source::QuerySource;
use crate::types::QuerySet;

pub(crate) const PLUGIN_VERSION: &str = env!("CARGO_PKG_VERSION");
pub(crate) const PLUGIN_ID: &str = "language.javascript";
pub(crate) const LANGUAGE_ID: &str = "javascript";
pub(crate) const DISPLAY_NAME: &str = "JavaScript";

pub(crate) const UPSTREAM_REPOSITORY: &str =
    "https://github.com/tree-sitter/tree-sitter-javascript";
pub(crate) const UPSTREAM_VERSION: &str = "tree-sitter-javascript 0.25.0";
pub(crate) const UPSTREAM_COMMIT: &str = "44c892e0be055ac465d5eeddae6d3e194424e7de";
pub(crate) const LICENSE_FILE: &str = "assets/licenses/javascript.LICENSE";

pub(crate) const EXTENSIONS: &[ManjaString] = &[
    ManjaString::from_bytes(b"js"),
    ManjaString::from_bytes(b"mjs"),
    ManjaString::from_bytes(b"cjs"),
    ManjaString::from_bytes(b"jsx"),
];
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
    locals: Some(QuerySource::mit(
        include_str!("../assets/queries/locals.scm"),
        UPSTREAM_REPOSITORY,
        UPSTREAM_VERSION,
        UPSTREAM_COMMIT,
        "queries/locals.scm",
        LICENSE_FILE,
    )),
    tags: None,
};

pub(crate) const GRAMMAR: unsafe extern "C" fn() -> *const c_void = GrammarCallbacks::grammar;

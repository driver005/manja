//! Crate-level constants for the `typescriptlang` language plugin.

use std::ffi::c_void;

use abi::{ManjaBracketPairV1, ManjaString};

use crate::grammar::GrammarCallbacks;
use crate::source::QuerySource;
use crate::types::QuerySet;

pub(crate) const PLUGIN_VERSION: &str = env!("CARGO_PKG_VERSION");
pub(crate) const PLUGIN_ID: &str = "language.typescript";
pub(crate) const LANGUAGE_ID: &str = "typescript";
pub(crate) const DISPLAY_NAME: &str = "TypeScript";

pub(crate) const UPSTREAM_REPOSITORY: &str =
    "https://github.com/tree-sitter/tree-sitter-typescript";
pub(crate) const UPSTREAM_VERSION: &str = "tree-sitter-typescript 0.23.2";
pub(crate) const UPSTREAM_COMMIT: &str = "f975a621f4e7f532fe322e13c4f79495e0a7b2e7";
pub(crate) const LICENSE_FILE: &str = "assets/licenses/typescript.LICENSE";

pub(crate) const EXTENSIONS: &[ManjaString] = &[
    ManjaString::from_bytes(b"ts"),
    ManjaString::from_bytes(b"mts"),
    ManjaString::from_bytes(b"cts"),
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
    injections: None,
    locals: Some(QuerySource::mit(
        include_str!("../assets/queries/locals.scm"),
        UPSTREAM_REPOSITORY,
        UPSTREAM_VERSION,
        UPSTREAM_COMMIT,
        "queries/locals.scm",
        LICENSE_FILE,
    )),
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

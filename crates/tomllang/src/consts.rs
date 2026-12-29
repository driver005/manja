//! Crate-level constants for the `tomllang` language plugin.

use std::ffi::c_void;

use abi::{ManjaBracketPairV1, ManjaString};

use crate::grammar::GrammarCallbacks;
use crate::source::QuerySource;
use crate::types::QuerySet;

pub(crate) const PLUGIN_VERSION: &str = env!("CARGO_PKG_VERSION");
pub(crate) const PLUGIN_ID: &str = "language.toml";
pub(crate) const LANGUAGE_ID: &str = "toml";
pub(crate) const DISPLAY_NAME: &str = "TOML";

pub(crate) const UPSTREAM_REPOSITORY: &str =
    "https://github.com/tree-sitter-grammars/tree-sitter-toml";
pub(crate) const UPSTREAM_VERSION: &str = "tree-sitter-toml-ng 0.7.0";
pub(crate) const UPSTREAM_COMMIT: &str = "64b56832c2cffe41758f28e05c756a3a98d16f41";
pub(crate) const LICENSE_FILE: &str = "assets/licenses/toml.LICENSE";

pub(crate) const EXTENSIONS: &[ManjaString] = &[ManjaString::from_bytes(b"toml")];
pub(crate) const FILENAMES: &[ManjaString] = &[
    ManjaString::from_bytes(b"Cargo.toml"),
    ManjaString::from_bytes(b"Cargo.lock"),
    ManjaString::from_bytes(b"pyproject.toml"),
];
pub(crate) const LINE_COMMENT: Option<&str> = Some("#");
pub(crate) const BLOCK_COMMENT: Option<(&str, &str)> = None;
pub(crate) const BRACKETS: &[ManjaBracketPairV1] = &[
    ManjaBracketPairV1 {
        open: ManjaString::from_bytes(b"{"),
        close: ManjaString::from_bytes(b"}"),
    },
    ManjaBracketPairV1 {
        open: ManjaString::from_bytes(b"["),
        close: ManjaString::from_bytes(b"]"),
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
    locals: None,
    tags: None,
};

pub(crate) const GRAMMAR: unsafe extern "C" fn() -> *const c_void = GrammarCallbacks::grammar;

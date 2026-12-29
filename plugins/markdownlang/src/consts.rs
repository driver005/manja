//! Crate-level constants for the `markdownlang` language plugin.

use std::ffi::c_void;

use abi::{ManjaBracketPairV1, ManjaString};

use crate::grammar::GrammarCallbacks;
use crate::source::QuerySource;
use crate::types::QuerySet;

pub(crate) const PLUGIN_VERSION: &str = env!("CARGO_PKG_VERSION");
pub(crate) const PLUGIN_ID: &str = "language.markdown";
pub(crate) const LANGUAGE_ID: &str = "markdown";
pub(crate) const DISPLAY_NAME: &str = "Markdown";

pub(crate) const UPSTREAM_REPOSITORY: &str =
    "https://github.com/tree-sitter-grammars/tree-sitter-markdown";
pub(crate) const UPSTREAM_VERSION: &str = "tree-sitter-md 0.5.4";
pub(crate) const UPSTREAM_COMMIT: &str = "41ff24a6c775492c543b09228aeb98d1cd2b3a0f";
pub(crate) const LICENSE_FILE: &str = "assets/licenses/md.LICENSE";

pub(crate) const EXTENSIONS: &[ManjaString] = &[
    ManjaString::from_bytes(b"md"),
    ManjaString::from_bytes(b"markdown"),
    ManjaString::from_bytes(b"mdown"),
    ManjaString::from_bytes(b"mkd"),
];
pub(crate) const FILENAMES: &[ManjaString] = &[];
pub(crate) const LINE_COMMENT: Option<&str> = None;
pub(crate) const BLOCK_COMMENT: Option<(&str, &str)> = Some(("<!--", "-->"));
pub(crate) const BRACKETS: &[ManjaBracketPairV1] = &[
    ManjaBracketPairV1 {
        open: ManjaString::from_bytes(b"["),
        close: ManjaString::from_bytes(b"]"),
    },
    ManjaBracketPairV1 {
        open: ManjaString::from_bytes(b"("),
        close: ManjaString::from_bytes(b")"),
    },
];

pub(crate) const QUERIES: QuerySet = QuerySet {
    highlights: Some(QuerySource::mit(
        include_str!("../assets/queries/highlights.scm"),
        UPSTREAM_REPOSITORY,
        UPSTREAM_VERSION,
        UPSTREAM_COMMIT,
        "tree-sitter-markdown/queries/highlights.scm",
        LICENSE_FILE,
    )),
    injections: Some(QuerySource::mit(
        include_str!("../assets/queries/injections.scm"),
        UPSTREAM_REPOSITORY,
        UPSTREAM_VERSION,
        UPSTREAM_COMMIT,
        "tree-sitter-markdown/queries/injections.scm",
        LICENSE_FILE,
    )),
    locals: None,
    tags: None,
};

pub(crate) const GRAMMAR: unsafe extern "C" fn() -> *const c_void = GrammarCallbacks::grammar;

//! Crate-level constants for the `htmllang` language plugin.

use std::ffi::c_void;

use abi::{ManjaBracketPairV1, ManjaString};

use crate::grammar::GrammarCallbacks;
use crate::source::QuerySource;
use crate::types::QuerySet;

pub(crate) const PLUGIN_VERSION: &str = env!("CARGO_PKG_VERSION");
pub(crate) const PLUGIN_ID: &str = "language.html";
pub(crate) const LANGUAGE_ID: &str = "html";
pub(crate) const DISPLAY_NAME: &str = "HTML";

pub(crate) const UPSTREAM_REPOSITORY: &str = "https://github.com/tree-sitter/tree-sitter-html";
pub(crate) const UPSTREAM_VERSION: &str = "tree-sitter-html 0.23.2";
pub(crate) const UPSTREAM_COMMIT: &str = "5a5ca8551a179998360b4a4ca2c0f366a35acc03";
pub(crate) const LICENSE_FILE: &str = "assets/licenses/html.LICENSE";

pub(crate) const EXTENSIONS: &[ManjaString] = &[
    ManjaString::from_bytes(b"html"),
    ManjaString::from_bytes(b"htm"),
    ManjaString::from_bytes(b"xhtml"),
];
pub(crate) const FILENAMES: &[ManjaString] = &[];
pub(crate) const LINE_COMMENT: Option<&str> = None;
pub(crate) const BLOCK_COMMENT: Option<(&str, &str)> = Some(("<!--", "-->"));
pub(crate) const BRACKETS: &[ManjaBracketPairV1] = &[];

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
    tags: None,
};

pub(crate) const GRAMMAR: unsafe extern "C" fn() -> *const c_void = GrammarCallbacks::grammar;

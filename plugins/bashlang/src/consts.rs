//! Crate-level constants for the `bashlang` language plugin.

use std::ffi::c_void;

use abi::{ManjaBracketPairV1, ManjaString};

use crate::grammar::GrammarCallbacks;
use crate::source::QuerySource;
use crate::types::QuerySet;

pub(crate) const PLUGIN_VERSION: &str = env!("CARGO_PKG_VERSION");
pub(crate) const PLUGIN_ID: &str = "language.bash";
pub(crate) const LANGUAGE_ID: &str = "bash";
pub(crate) const DISPLAY_NAME: &str = "Bash";

pub(crate) const UPSTREAM_REPOSITORY: &str = "https://github.com/tree-sitter/tree-sitter-bash";
pub(crate) const UPSTREAM_VERSION: &str = "tree-sitter-bash 0.25.1";
pub(crate) const UPSTREAM_COMMIT: &str = "a06c2e4415e9bc0346c6b86d401879ffb44058f7";
pub(crate) const LICENSE_FILE: &str = "assets/licenses/bash.LICENSE";

pub(crate) const EXTENSIONS: &[ManjaString] = &[
    ManjaString::from_bytes(b"sh"),
    ManjaString::from_bytes(b"bash"),
    ManjaString::from_bytes(b"zsh"),
    ManjaString::from_bytes(b"ksh"),
];
pub(crate) const FILENAMES: &[ManjaString] = &[
    ManjaString::from_bytes(b".bashrc"),
    ManjaString::from_bytes(b".bash_profile"),
    ManjaString::from_bytes(b".bash_logout"),
    ManjaString::from_bytes(b".profile"),
    ManjaString::from_bytes(b".zshrc"),
    ManjaString::from_bytes(b".zshenv"),
];
pub(crate) const LINE_COMMENT: Option<&str> = Some("#");
pub(crate) const BLOCK_COMMENT: Option<(&str, &str)> = None;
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
    locals: None,
    tags: None,
};

pub(crate) const GRAMMAR: unsafe extern "C" fn() -> *const c_void = GrammarCallbacks::grammar;

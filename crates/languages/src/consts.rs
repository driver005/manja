use std::ffi::c_void;

use abi::{ManjaBracketPairV1, ManjaString};

use crate::definition::{QuerySet, QuerySource};
use crate::grammar::GrammarCallbacks;

pub(crate) const RUST_UPSTREAM: &str = "https://github.com/tree-sitter/tree-sitter-rust";
pub(crate) const RUST_VERSION: &str = "tree-sitter-rust 0.24.2";
pub(crate) const RUST_COMMIT: &str = "e2bee853694a1d3e0f6ef308fe3674542fec95d7";
pub(crate) const RUST_LICENSE: &str = "assets/licenses/rust.LICENSE";

pub(crate) const JSON_UPSTREAM: &str = "https://github.com/tree-sitter/tree-sitter-json";
pub(crate) const JSON_VERSION: &str = "tree-sitter-json 0.24.8";
pub(crate) const JSON_COMMIT: &str = "ee35a6ebefcef0c5c416c0d1ccec7370cfca5a24";
pub(crate) const JSON_LICENSE: &str = "assets/licenses/json.LICENSE";

pub(crate) const MD_UPSTREAM: &str = "https://github.com/tree-sitter-grammars/tree-sitter-markdown";
pub(crate) const MD_VERSION: &str = "tree-sitter-md 0.5.4";
pub(crate) const MD_COMMIT: &str = "41ff24a6c775492c543b09228aeb98d1cd2b3a0f";
pub(crate) const MD_LICENSE: &str = "assets/licenses/md.LICENSE";

pub(crate) const TOML_UPSTREAM: &str = "https://github.com/tree-sitter-grammars/tree-sitter-toml";
pub(crate) const TOML_VERSION: &str = "tree-sitter-toml-ng 0.7.0";
pub(crate) const TOML_COMMIT: &str = "64b56832c2cffe41758f28e05c756a3a98d16f41";
pub(crate) const TOML_LICENSE: &str = "assets/licenses/toml.LICENSE";

pub(crate) const TS_UPSTREAM: &str = "https://github.com/tree-sitter/tree-sitter-typescript";
pub(crate) const TS_VERSION: &str = "tree-sitter-typescript 0.23.2";
pub(crate) const TS_COMMIT: &str = "f975a621f4e7f532fe322e13c4f79495e0a7b2e7";
pub(crate) const TS_LICENSE: &str = "assets/licenses/typescript.LICENSE";

pub(crate) const PYTHON_UPSTREAM: &str = "https://github.com/tree-sitter/tree-sitter-python";
pub(crate) const PYTHON_VERSION: &str = "tree-sitter-python 0.25.0";
pub(crate) const PYTHON_COMMIT: &str = "293fdc02038ee2bf0e2e206711b69c90ac0d413f";
pub(crate) const PYTHON_LICENSE: &str = "assets/licenses/python.LICENSE";

pub(crate) const YAML_UPSTREAM: &str = "https://github.com/tree-sitter-grammars/tree-sitter-yaml";
pub(crate) const YAML_VERSION: &str = "tree-sitter-yaml 0.7.2";
pub(crate) const YAML_COMMIT: &str = "7708026449bed86239b1cd5bce6e3c34dbca6415";
pub(crate) const YAML_LICENSE: &str = "assets/licenses/yaml.LICENSE";

pub(crate) const BASH_UPSTREAM: &str = "https://github.com/tree-sitter/tree-sitter-bash";
pub(crate) const BASH_VERSION: &str = "tree-sitter-bash 0.25.1";
pub(crate) const BASH_COMMIT: &str = "a06c2e4415e9bc0346c6b86d401879ffb44058f7";
pub(crate) const BASH_LICENSE: &str = "assets/licenses/bash.LICENSE";

pub(crate) const JS_UPSTREAM: &str = "https://github.com/tree-sitter/tree-sitter-javascript";
pub(crate) const JS_VERSION: &str = "tree-sitter-javascript 0.25.0";
pub(crate) const JS_COMMIT: &str = "44c892e0be055ac465d5eeddae6d3e194424e7de";
pub(crate) const JS_LICENSE: &str = "assets/licenses/javascript.LICENSE";

pub(crate) const CSS_UPSTREAM: &str = "https://github.com/tree-sitter/tree-sitter-css";
pub(crate) const CSS_VERSION: &str = "tree-sitter-css 0.23.2";
pub(crate) const CSS_COMMIT: &str = "c0d581e32d183a536731ed6c3a72758b27e20411";
pub(crate) const CSS_LICENSE: &str = "assets/licenses/css.LICENSE";

pub(crate) const HTML_UPSTREAM: &str = "https://github.com/tree-sitter/tree-sitter-html";
pub(crate) const HTML_VERSION: &str = "tree-sitter-html 0.23.2";
pub(crate) const HTML_COMMIT: &str = "5a5ca8551a179998360b4a4ca2c0f366a35acc03";
pub(crate) const HTML_LICENSE: &str = "assets/licenses/html.LICENSE";

pub(crate) const QUERIES_RUST: QuerySet = QuerySet {
    highlights: Some(QuerySource::mit(
        include_str!("../assets/queries/rust/highlights.scm"),
        RUST_UPSTREAM,
        RUST_VERSION,
        RUST_COMMIT,
        "queries/highlights.scm",
        RUST_LICENSE,
    )),
    injections: Some(QuerySource::mit(
        include_str!("../assets/queries/rust/injections.scm"),
        RUST_UPSTREAM,
        RUST_VERSION,
        RUST_COMMIT,
        "queries/injections.scm",
        RUST_LICENSE,
    )),
    locals: None,
    tags: Some(QuerySource::mit(
        include_str!("../assets/queries/rust/tags.scm"),
        RUST_UPSTREAM,
        RUST_VERSION,
        RUST_COMMIT,
        "queries/tags.scm",
        RUST_LICENSE,
    )),
};

pub(crate) const QUERIES_JSON: QuerySet = QuerySet {
    highlights: Some(QuerySource::mit(
        include_str!("../assets/queries/json/highlights.scm"),
        JSON_UPSTREAM,
        JSON_VERSION,
        JSON_COMMIT,
        "queries/highlights.scm",
        JSON_LICENSE,
    )),
    injections: None,
    locals: None,
    tags: None,
};

pub(crate) const QUERIES_MARKDOWN: QuerySet = QuerySet {
    highlights: Some(QuerySource::mit(
        include_str!("../assets/queries/markdown/highlights.scm"),
        MD_UPSTREAM,
        MD_VERSION,
        MD_COMMIT,
        "tree-sitter-markdown/queries/highlights.scm",
        MD_LICENSE,
    )),
    injections: Some(QuerySource::mit(
        include_str!("../assets/queries/markdown/injections.scm"),
        MD_UPSTREAM,
        MD_VERSION,
        MD_COMMIT,
        "tree-sitter-markdown/queries/injections.scm",
        MD_LICENSE,
    )),
    locals: None,
    tags: None,
};

pub(crate) const QUERIES_MARKDOWN_INLINE: QuerySet = QuerySet {
    highlights: Some(QuerySource::mit(
        include_str!("../assets/queries/markdown_inline/highlights.scm"),
        MD_UPSTREAM,
        MD_VERSION,
        MD_COMMIT,
        "tree-sitter-markdown-inline/queries/highlights.scm",
        MD_LICENSE,
    )),
    injections: Some(QuerySource::mit(
        include_str!("../assets/queries/markdown_inline/injections.scm"),
        MD_UPSTREAM,
        MD_VERSION,
        MD_COMMIT,
        "tree-sitter-markdown-inline/queries/injections.scm",
        MD_LICENSE,
    )),
    locals: None,
    tags: None,
};

pub(crate) const QUERIES_TOML: QuerySet = QuerySet {
    highlights: Some(QuerySource::mit(
        include_str!("../assets/queries/toml/highlights.scm"),
        TOML_UPSTREAM,
        TOML_VERSION,
        TOML_COMMIT,
        "queries/highlights.scm",
        TOML_LICENSE,
    )),
    injections: None,
    locals: None,
    tags: None,
};

pub(crate) const QUERIES_TYPESCRIPT: QuerySet = QuerySet {
    highlights: Some(QuerySource::mit(
        include_str!("../assets/queries/typescript/highlights.scm"),
        TS_UPSTREAM,
        TS_VERSION,
        TS_COMMIT,
        "queries/highlights.scm",
        TS_LICENSE,
    )),
    injections: None,
    locals: Some(QuerySource::mit(
        include_str!("../assets/queries/typescript/locals.scm"),
        TS_UPSTREAM,
        TS_VERSION,
        TS_COMMIT,
        "queries/locals.scm",
        TS_LICENSE,
    )),
    tags: Some(QuerySource::mit(
        include_str!("../assets/queries/typescript/tags.scm"),
        TS_UPSTREAM,
        TS_VERSION,
        TS_COMMIT,
        "queries/tags.scm",
        TS_LICENSE,
    )),
};

pub(crate) const QUERIES_PYTHON: QuerySet = QuerySet {
    highlights: Some(QuerySource::mit(
        include_str!("../assets/queries/python/highlights.scm"),
        PYTHON_UPSTREAM,
        PYTHON_VERSION,
        PYTHON_COMMIT,
        "queries/highlights.scm",
        PYTHON_LICENSE,
    )),
    injections: None,
    locals: None,
    tags: Some(QuerySource::mit(
        include_str!("../assets/queries/python/tags.scm"),
        PYTHON_UPSTREAM,
        PYTHON_VERSION,
        PYTHON_COMMIT,
        "queries/tags.scm",
        PYTHON_LICENSE,
    )),
};

pub(crate) const QUERIES_YAML: QuerySet = QuerySet {
    highlights: Some(QuerySource::mit(
        include_str!("../assets/queries/yaml/highlights.scm"),
        YAML_UPSTREAM,
        YAML_VERSION,
        YAML_COMMIT,
        "queries/highlights.scm",
        YAML_LICENSE,
    )),
    injections: None,
    locals: None,
    tags: None,
};

pub(crate) const QUERIES_BASH: QuerySet = QuerySet {
    highlights: Some(QuerySource::mit(
        include_str!("../assets/queries/bash/highlights.scm"),
        BASH_UPSTREAM,
        BASH_VERSION,
        BASH_COMMIT,
        "queries/highlights.scm",
        BASH_LICENSE,
    )),
    injections: None,
    locals: None,
    tags: None,
};

pub(crate) const QUERIES_JAVASCRIPT: QuerySet = QuerySet {
    highlights: Some(QuerySource::mit(
        include_str!("../assets/queries/javascript/highlights.scm"),
        JS_UPSTREAM,
        JS_VERSION,
        JS_COMMIT,
        "queries/highlights.scm",
        JS_LICENSE,
    )),
    injections: Some(QuerySource::mit(
        include_str!("../assets/queries/javascript/injections.scm"),
        JS_UPSTREAM,
        JS_VERSION,
        JS_COMMIT,
        "queries/injections.scm",
        JS_LICENSE,
    )),
    locals: Some(QuerySource::mit(
        include_str!("../assets/queries/javascript/locals.scm"),
        JS_UPSTREAM,
        JS_VERSION,
        JS_COMMIT,
        "queries/locals.scm",
        JS_LICENSE,
    )),
    tags: None,
};

pub(crate) const QUERIES_CSS: QuerySet = QuerySet {
    highlights: Some(QuerySource::mit(
        include_str!("../assets/queries/css/highlights.scm"),
        CSS_UPSTREAM,
        CSS_VERSION,
        CSS_COMMIT,
        "queries/highlights.scm",
        CSS_LICENSE,
    )),
    injections: None,
    locals: None,
    tags: None,
};

pub(crate) const QUERIES_HTML: QuerySet = QuerySet {
    highlights: Some(QuerySource::mit(
        include_str!("../assets/queries/html/highlights.scm"),
        HTML_UPSTREAM,
        HTML_VERSION,
        HTML_COMMIT,
        "queries/highlights.scm",
        HTML_LICENSE,
    )),
    injections: Some(QuerySource::mit(
        include_str!("../assets/queries/html/injections.scm"),
        HTML_UPSTREAM,
        HTML_VERSION,
        HTML_COMMIT,
        "queries/injections.scm",
        HTML_LICENSE,
    )),
    locals: None,
    tags: None,
};

pub(crate) const EXTENSIONS_RUST: &[ManjaString] = &[ManjaString::from_bytes(b"rs")];
pub(crate) const EXTENSIONS_JSON: &[ManjaString] = &[
    ManjaString::from_bytes(b"json"),
    ManjaString::from_bytes(b"jsonc"),
];
pub(crate) const EXTENSIONS_MARKDOWN: &[ManjaString] = &[
    ManjaString::from_bytes(b"md"),
    ManjaString::from_bytes(b"markdown"),
    ManjaString::from_bytes(b"mdown"),
    ManjaString::from_bytes(b"mkd"),
];
pub(crate) const EXTENSIONS_EMPTY: &[ManjaString] = &[];
pub(crate) const EXTENSIONS_TOML: &[ManjaString] = &[ManjaString::from_bytes(b"toml")];
pub(crate) const EXTENSIONS_TYPESCRIPT: &[ManjaString] = &[
    ManjaString::from_bytes(b"ts"),
    ManjaString::from_bytes(b"mts"),
    ManjaString::from_bytes(b"cts"),
];
pub(crate) const EXTENSIONS_TSX: &[ManjaString] = &[ManjaString::from_bytes(b"tsx")];
pub(crate) const EXTENSIONS_PYTHON: &[ManjaString] = &[
    ManjaString::from_bytes(b"py"),
    ManjaString::from_bytes(b"pyi"),
    ManjaString::from_bytes(b"pyw"),
];
pub(crate) const EXTENSIONS_YAML: &[ManjaString] = &[
    ManjaString::from_bytes(b"yaml"),
    ManjaString::from_bytes(b"yml"),
];
pub(crate) const EXTENSIONS_BASH: &[ManjaString] = &[
    ManjaString::from_bytes(b"sh"),
    ManjaString::from_bytes(b"bash"),
    ManjaString::from_bytes(b"zsh"),
    ManjaString::from_bytes(b"ksh"),
];
pub(crate) const EXTENSIONS_JAVASCRIPT: &[ManjaString] = &[
    ManjaString::from_bytes(b"js"),
    ManjaString::from_bytes(b"mjs"),
    ManjaString::from_bytes(b"cjs"),
    ManjaString::from_bytes(b"jsx"),
];
pub(crate) const EXTENSIONS_CSS: &[ManjaString] = &[ManjaString::from_bytes(b"css")];
pub(crate) const EXTENSIONS_HTML: &[ManjaString] = &[
    ManjaString::from_bytes(b"html"),
    ManjaString::from_bytes(b"htm"),
    ManjaString::from_bytes(b"xhtml"),
];

pub(crate) const FILENAMES_EMPTY: &[ManjaString] = &[];
pub(crate) const FILENAMES_TOML: &[ManjaString] = &[
    ManjaString::from_bytes(b"Cargo.toml"),
    ManjaString::from_bytes(b"Cargo.lock"),
    ManjaString::from_bytes(b"pyproject.toml"),
];
pub(crate) const FILENAMES_BASH: &[ManjaString] = &[
    ManjaString::from_bytes(b".bashrc"),
    ManjaString::from_bytes(b".bash_profile"),
    ManjaString::from_bytes(b".bash_logout"),
    ManjaString::from_bytes(b".profile"),
    ManjaString::from_bytes(b".zshrc"),
    ManjaString::from_bytes(b".zshenv"),
];

pub(crate) const BRACKETS_C: &[ManjaBracketPairV1] = &[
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
pub(crate) const BRACKETS_MARKDOWN: &[ManjaBracketPairV1] = &[
    ManjaBracketPairV1 {
        open: ManjaString::from_bytes(b"["),
        close: ManjaString::from_bytes(b"]"),
    },
    ManjaBracketPairV1 {
        open: ManjaString::from_bytes(b"("),
        close: ManjaString::from_bytes(b")"),
    },
];
pub(crate) const BRACKETS_CURLY_SQUARE: &[ManjaBracketPairV1] = &[
    ManjaBracketPairV1 {
        open: ManjaString::from_bytes(b"{"),
        close: ManjaString::from_bytes(b"}"),
    },
    ManjaBracketPairV1 {
        open: ManjaString::from_bytes(b"["),
        close: ManjaString::from_bytes(b"]"),
    },
];
pub(crate) const BRACKETS_EMPTY: &[ManjaBracketPairV1] = &[];


pub(crate) const HIDDEN_LANGUAGE_IDS: &[&str] = &["markdown_inline"];

impl QuerySet {
    /// Empty query set.
    pub const EMPTY: QuerySet = QuerySet {
        highlights: None,
        injections: None,
        locals: None,
        tags: None,
    };
}

impl GrammarCallbacks {
    pub(crate) const RUST: unsafe extern "C" fn() -> *const c_void = Self::rust;
    pub(crate) const JSON: unsafe extern "C" fn() -> *const c_void = Self::json;
    pub(crate) const MARKDOWN: unsafe extern "C" fn() -> *const c_void = Self::markdown;
    pub(crate) const MARKDOWN_INLINE: unsafe extern "C" fn() -> *const c_void =
        Self::markdown_inline;
    pub(crate) const TOML: unsafe extern "C" fn() -> *const c_void = Self::toml;
    pub(crate) const TYPESCRIPT: unsafe extern "C" fn() -> *const c_void = Self::typescript;
    pub(crate) const TSX: unsafe extern "C" fn() -> *const c_void = Self::tsx;
    pub(crate) const PYTHON: unsafe extern "C" fn() -> *const c_void = Self::python;
    pub(crate) const YAML: unsafe extern "C" fn() -> *const c_void = Self::yaml;
    pub(crate) const BASH: unsafe extern "C" fn() -> *const c_void = Self::bash;
    pub(crate) const JAVASCRIPT: unsafe extern "C" fn() -> *const c_void = Self::javascript;
    pub(crate) const CSS: unsafe extern "C" fn() -> *const c_void = Self::css;
    pub(crate) const HTML: unsafe extern "C" fn() -> *const c_void = Self::html;
}

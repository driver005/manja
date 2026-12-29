use std::collections::HashMap;
use std::ffi::c_void;
use std::path::Path;

use abi::{
    ManjaBracketPairV1, ManjaHostApiV1, ManjaLanguageDescriptorV1, ManjaPluginDescriptorV1,
    ManjaStatus, ManjaString, PluginAbi,
};

use crate::definition::{QuerySet, QuerySource};
use crate::grammar::GrammarCallbacks;

const RUST_UPSTREAM: &str = "https://github.com/tree-sitter/tree-sitter-rust";
const RUST_VERSION: &str = "tree-sitter-rust 0.24.2";
const RUST_COMMIT: &str = "e2bee853694a1d3e0f6ef308fe3674542fec95d7";
const RUST_LICENSE: &str = "assets/licenses/rust.LICENSE";

const JSON_UPSTREAM: &str = "https://github.com/tree-sitter/tree-sitter-json";
const JSON_VERSION: &str = "tree-sitter-json 0.24.8";
const JSON_COMMIT: &str = "ee35a6ebefcef0c5c416c0d1ccec7370cfca5a24";
const JSON_LICENSE: &str = "assets/licenses/json.LICENSE";

const MD_UPSTREAM: &str = "https://github.com/tree-sitter-grammars/tree-sitter-markdown";
const MD_VERSION: &str = "tree-sitter-md 0.5.4";
const MD_COMMIT: &str = "41ff24a6c775492c543b09228aeb98d1cd2b3a0f";
const MD_LICENSE: &str = "assets/licenses/md.LICENSE";

const TOML_UPSTREAM: &str = "https://github.com/tree-sitter-grammars/tree-sitter-toml";
const TOML_VERSION: &str = "tree-sitter-toml-ng 0.7.0";
const TOML_COMMIT: &str = "64b56832c2cffe41758f28e05c756a3a98d16f41";
const TOML_LICENSE: &str = "assets/licenses/toml.LICENSE";

const TS_UPSTREAM: &str = "https://github.com/tree-sitter/tree-sitter-typescript";
const TS_VERSION: &str = "tree-sitter-typescript 0.23.2";
const TS_COMMIT: &str = "f975a621f4e7f532fe322e13c4f79495e0a7b2e7";
const TS_LICENSE: &str = "assets/licenses/typescript.LICENSE";

const PYTHON_UPSTREAM: &str = "https://github.com/tree-sitter/tree-sitter-python";
const PYTHON_VERSION: &str = "tree-sitter-python 0.25.0";
const PYTHON_COMMIT: &str = "293fdc02038ee2bf0e2e206711b69c90ac0d413f";
const PYTHON_LICENSE: &str = "assets/licenses/python.LICENSE";

const YAML_UPSTREAM: &str = "https://github.com/tree-sitter-grammars/tree-sitter-yaml";
const YAML_VERSION: &str = "tree-sitter-yaml 0.7.2";
const YAML_COMMIT: &str = "7708026449bed86239b1cd5bce6e3c34dbca6415";
const YAML_LICENSE: &str = "assets/licenses/yaml.LICENSE";

const BASH_UPSTREAM: &str = "https://github.com/tree-sitter/tree-sitter-bash";
const BASH_VERSION: &str = "tree-sitter-bash 0.25.1";
const BASH_COMMIT: &str = "a06c2e4415e9bc0346c6b86d401879ffb44058f7";
const BASH_LICENSE: &str = "assets/licenses/bash.LICENSE";

const JS_UPSTREAM: &str = "https://github.com/tree-sitter/tree-sitter-javascript";
const JS_VERSION: &str = "tree-sitter-javascript 0.25.0";
const JS_COMMIT: &str = "44c892e0be055ac465d5eeddae6d3e194424e7de";
const JS_LICENSE: &str = "assets/licenses/javascript.LICENSE";

const CSS_UPSTREAM: &str = "https://github.com/tree-sitter/tree-sitter-css";
const CSS_VERSION: &str = "tree-sitter-css 0.23.2";
const CSS_COMMIT: &str = "c0d581e32d183a536731ed6c3a72758b27e20411";
const CSS_LICENSE: &str = "assets/licenses/css.LICENSE";

const HTML_UPSTREAM: &str = "https://github.com/tree-sitter/tree-sitter-html";
const HTML_VERSION: &str = "tree-sitter-html 0.23.2";
const HTML_COMMIT: &str = "5a5ca8551a179998360b4a4ca2c0f366a35acc03";
const HTML_LICENSE: &str = "assets/licenses/html.LICENSE";

const QUERIES_RUST: QuerySet = QuerySet {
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

const QUERIES_JSON: QuerySet = QuerySet {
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

const QUERIES_MARKDOWN: QuerySet = QuerySet {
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

const QUERIES_MARKDOWN_INLINE: QuerySet = QuerySet {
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

const QUERIES_TOML: QuerySet = QuerySet {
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

const QUERIES_TYPESCRIPT: QuerySet = QuerySet {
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

const QUERIES_PYTHON: QuerySet = QuerySet {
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

const QUERIES_YAML: QuerySet = QuerySet {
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

const QUERIES_BASH: QuerySet = QuerySet {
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

const QUERIES_JAVASCRIPT: QuerySet = QuerySet {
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

const QUERIES_CSS: QuerySet = QuerySet {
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

const QUERIES_HTML: QuerySet = QuerySet {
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

const EXTENSIONS_RUST: &[ManjaString] = &[ManjaString::from_bytes(b"rs")];
const EXTENSIONS_JSON: &[ManjaString] = &[
    ManjaString::from_bytes(b"json"),
    ManjaString::from_bytes(b"jsonc"),
];
const EXTENSIONS_MARKDOWN: &[ManjaString] = &[
    ManjaString::from_bytes(b"md"),
    ManjaString::from_bytes(b"markdown"),
    ManjaString::from_bytes(b"mdown"),
    ManjaString::from_bytes(b"mkd"),
];
const EXTENSIONS_EMPTY: &[ManjaString] = &[];
const EXTENSIONS_TOML: &[ManjaString] = &[ManjaString::from_bytes(b"toml")];
const EXTENSIONS_TYPESCRIPT: &[ManjaString] = &[
    ManjaString::from_bytes(b"ts"),
    ManjaString::from_bytes(b"mts"),
    ManjaString::from_bytes(b"cts"),
];
const EXTENSIONS_TSX: &[ManjaString] = &[ManjaString::from_bytes(b"tsx")];
const EXTENSIONS_PYTHON: &[ManjaString] = &[
    ManjaString::from_bytes(b"py"),
    ManjaString::from_bytes(b"pyi"),
    ManjaString::from_bytes(b"pyw"),
];
const EXTENSIONS_YAML: &[ManjaString] = &[
    ManjaString::from_bytes(b"yaml"),
    ManjaString::from_bytes(b"yml"),
];
const EXTENSIONS_BASH: &[ManjaString] = &[
    ManjaString::from_bytes(b"sh"),
    ManjaString::from_bytes(b"bash"),
    ManjaString::from_bytes(b"zsh"),
    ManjaString::from_bytes(b"ksh"),
];
const EXTENSIONS_JAVASCRIPT: &[ManjaString] = &[
    ManjaString::from_bytes(b"js"),
    ManjaString::from_bytes(b"mjs"),
    ManjaString::from_bytes(b"cjs"),
    ManjaString::from_bytes(b"jsx"),
];
const EXTENSIONS_CSS: &[ManjaString] = &[ManjaString::from_bytes(b"css")];
const EXTENSIONS_HTML: &[ManjaString] = &[
    ManjaString::from_bytes(b"html"),
    ManjaString::from_bytes(b"htm"),
    ManjaString::from_bytes(b"xhtml"),
];

const FILENAMES_EMPTY: &[ManjaString] = &[];
const FILENAMES_TOML: &[ManjaString] = &[
    ManjaString::from_bytes(b"Cargo.toml"),
    ManjaString::from_bytes(b"Cargo.lock"),
    ManjaString::from_bytes(b"pyproject.toml"),
];
const FILENAMES_BASH: &[ManjaString] = &[
    ManjaString::from_bytes(b".bashrc"),
    ManjaString::from_bytes(b".bash_profile"),
    ManjaString::from_bytes(b".bash_logout"),
    ManjaString::from_bytes(b".profile"),
    ManjaString::from_bytes(b".zshrc"),
    ManjaString::from_bytes(b".zshenv"),
];

const BRACKETS_C: &[ManjaBracketPairV1] = &[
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
const BRACKETS_MARKDOWN: &[ManjaBracketPairV1] = &[
    ManjaBracketPairV1 {
        open: ManjaString::from_bytes(b"["),
        close: ManjaString::from_bytes(b"]"),
    },
    ManjaBracketPairV1 {
        open: ManjaString::from_bytes(b"("),
        close: ManjaString::from_bytes(b")"),
    },
];
const BRACKETS_CURLY_SQUARE: &[ManjaBracketPairV1] = &[
    ManjaBracketPairV1 {
        open: ManjaString::from_bytes(b"{"),
        close: ManjaString::from_bytes(b"}"),
    },
    ManjaBracketPairV1 {
        open: ManjaString::from_bytes(b"["),
        close: ManjaString::from_bytes(b"]"),
    },
];
const BRACKETS_EMPTY: &[ManjaBracketPairV1] = &[];

/// Static cell for immutable ABI descriptors whose raw pointers are only
/// read. The referenced strings and arrays live in static memory for the whole
/// process.
#[repr(transparent)]
struct SyncStatic<T>(T);

// SAFETY: Every stored descriptor is immutable and points only at immutable
// static data or C ABI function pointers. No interior mutability is exposed.
unsafe impl<T> Sync for SyncStatic<T> {}

static RUST_LANGUAGE: SyncStatic<ManjaLanguageDescriptorV1> = SyncStatic(
    LanguageSpec {
        id: "rust",
        display_name: "Rust",
        extensions: EXTENSIONS_RUST,
        filenames: FILENAMES_EMPTY,
        line_comment: Some("//"),
        block_comment: Some(("/*", "*/")),
        brackets: BRACKETS_C,
        queries: QUERIES_RUST,
        get_grammar: GrammarCallbacks::RUST,
    }
    .into_descriptor(),
);
static JSON_LANGUAGE: SyncStatic<ManjaLanguageDescriptorV1> = SyncStatic(
    LanguageSpec {
        id: "json",
        display_name: "JSON",
        extensions: EXTENSIONS_JSON,
        filenames: FILENAMES_EMPTY,
        line_comment: None,
        block_comment: None,
        brackets: BRACKETS_CURLY_SQUARE,
        queries: QUERIES_JSON,
        get_grammar: GrammarCallbacks::JSON,
    }
    .into_descriptor(),
);
static MARKDOWN_LANGUAGE: SyncStatic<ManjaLanguageDescriptorV1> = SyncStatic(
    LanguageSpec {
        id: "markdown",
        display_name: "Markdown",
        extensions: EXTENSIONS_MARKDOWN,
        filenames: FILENAMES_EMPTY,
        line_comment: None,
        block_comment: Some(("<!--", "-->")),
        brackets: BRACKETS_MARKDOWN,
        queries: QUERIES_MARKDOWN,
        get_grammar: GrammarCallbacks::MARKDOWN,
    }
    .into_descriptor(),
);
static MARKDOWN_INLINE_LANGUAGE: SyncStatic<ManjaLanguageDescriptorV1> = SyncStatic(
    LanguageSpec {
        id: "markdown_inline",
        display_name: "Markdown Inline",
        extensions: EXTENSIONS_EMPTY,
        filenames: FILENAMES_EMPTY,
        line_comment: None,
        block_comment: None,
        brackets: BRACKETS_MARKDOWN,
        queries: QUERIES_MARKDOWN_INLINE,
        get_grammar: GrammarCallbacks::MARKDOWN_INLINE,
    }
    .into_descriptor(),
);
static TOML_LANGUAGE: SyncStatic<ManjaLanguageDescriptorV1> = SyncStatic(
    LanguageSpec {
        id: "toml",
        display_name: "TOML",
        extensions: EXTENSIONS_TOML,
        filenames: FILENAMES_TOML,
        line_comment: Some("#"),
        block_comment: None,
        brackets: BRACKETS_CURLY_SQUARE,
        queries: QUERIES_TOML,
        get_grammar: GrammarCallbacks::TOML,
    }
    .into_descriptor(),
);
static TYPESCRIPT_LANGUAGE: SyncStatic<ManjaLanguageDescriptorV1> = SyncStatic(
    LanguageSpec {
        id: "typescript",
        display_name: "TypeScript",
        extensions: EXTENSIONS_TYPESCRIPT,
        filenames: FILENAMES_EMPTY,
        line_comment: Some("//"),
        block_comment: Some(("/*", "*/")),
        brackets: BRACKETS_C,
        queries: QUERIES_TYPESCRIPT,
        get_grammar: GrammarCallbacks::TYPESCRIPT,
    }
    .into_descriptor(),
);
static TSX_LANGUAGE: SyncStatic<ManjaLanguageDescriptorV1> = SyncStatic(
    LanguageSpec {
        id: "tsx",
        display_name: "TSX",
        extensions: EXTENSIONS_TSX,
        filenames: FILENAMES_EMPTY,
        line_comment: Some("//"),
        block_comment: Some(("/*", "*/")),
        brackets: BRACKETS_C,
        queries: QUERIES_TYPESCRIPT,
        get_grammar: GrammarCallbacks::TSX,
    }
    .into_descriptor(),
);
static PYTHON_LANGUAGE: SyncStatic<ManjaLanguageDescriptorV1> = SyncStatic(
    LanguageSpec {
        id: "python",
        display_name: "Python",
        extensions: EXTENSIONS_PYTHON,
        filenames: FILENAMES_EMPTY,
        line_comment: Some("#"),
        block_comment: None,
        brackets: BRACKETS_C,
        queries: QUERIES_PYTHON,
        get_grammar: GrammarCallbacks::PYTHON,
    }
    .into_descriptor(),
);
static YAML_LANGUAGE: SyncStatic<ManjaLanguageDescriptorV1> = SyncStatic(
    LanguageSpec {
        id: "yaml",
        display_name: "YAML",
        extensions: EXTENSIONS_YAML,
        filenames: FILENAMES_EMPTY,
        line_comment: Some("#"),
        block_comment: None,
        brackets: BRACKETS_CURLY_SQUARE,
        queries: QUERIES_YAML,
        get_grammar: GrammarCallbacks::YAML,
    }
    .into_descriptor(),
);
static BASH_LANGUAGE: SyncStatic<ManjaLanguageDescriptorV1> = SyncStatic(
    LanguageSpec {
        id: "bash",
        display_name: "Bash",
        extensions: EXTENSIONS_BASH,
        filenames: FILENAMES_BASH,
        line_comment: Some("#"),
        block_comment: None,
        brackets: BRACKETS_C,
        queries: QUERIES_BASH,
        get_grammar: GrammarCallbacks::BASH,
    }
    .into_descriptor(),
);
static JAVASCRIPT_LANGUAGE: SyncStatic<ManjaLanguageDescriptorV1> = SyncStatic(
    LanguageSpec {
        id: "javascript",
        display_name: "JavaScript",
        extensions: EXTENSIONS_JAVASCRIPT,
        filenames: FILENAMES_EMPTY,
        line_comment: Some("//"),
        block_comment: Some(("/*", "*/")),
        brackets: BRACKETS_C,
        queries: QUERIES_JAVASCRIPT,
        get_grammar: GrammarCallbacks::JAVASCRIPT,
    }
    .into_descriptor(),
);
static CSS_LANGUAGE: SyncStatic<ManjaLanguageDescriptorV1> = SyncStatic(
    LanguageSpec {
        id: "css",
        display_name: "CSS",
        extensions: EXTENSIONS_CSS,
        filenames: FILENAMES_EMPTY,
        line_comment: None,
        block_comment: Some(("/*", "*/")),
        brackets: BRACKETS_C,
        queries: QUERIES_CSS,
        get_grammar: GrammarCallbacks::CSS,
    }
    .into_descriptor(),
);
static HTML_LANGUAGE: SyncStatic<ManjaLanguageDescriptorV1> = SyncStatic(
    LanguageSpec {
        id: "html",
        display_name: "HTML",
        extensions: EXTENSIONS_HTML,
        filenames: FILENAMES_EMPTY,
        line_comment: None,
        block_comment: Some(("<!--", "-->")),
        brackets: BRACKETS_EMPTY,
        queries: QUERIES_HTML,
        get_grammar: GrammarCallbacks::HTML,
    }
    .into_descriptor(),
);

static RUST_PLUGIN: SyncStatic<ManjaPluginDescriptorV1> = SyncStatic(DescriptorFactory::plugin(
    "language.rust",
    LanguageActivations::rust,
));
static JSON_PLUGIN: SyncStatic<ManjaPluginDescriptorV1> = SyncStatic(DescriptorFactory::plugin(
    "language.json",
    LanguageActivations::json,
));
static MARKDOWN_PLUGIN: SyncStatic<ManjaPluginDescriptorV1> = SyncStatic(
    DescriptorFactory::plugin("language.markdown", LanguageActivations::markdown),
);
static MARKDOWN_INLINE_PLUGIN: SyncStatic<ManjaPluginDescriptorV1> =
    SyncStatic(DescriptorFactory::plugin(
        "language.markdown_inline",
        LanguageActivations::markdown_inline,
    ));
static TOML_PLUGIN: SyncStatic<ManjaPluginDescriptorV1> = SyncStatic(DescriptorFactory::plugin(
    "language.toml",
    LanguageActivations::toml,
));
static TYPESCRIPT_PLUGIN: SyncStatic<ManjaPluginDescriptorV1> = SyncStatic(
    DescriptorFactory::plugin("language.typescript", LanguageActivations::typescript),
);
static TSX_PLUGIN: SyncStatic<ManjaPluginDescriptorV1> = SyncStatic(DescriptorFactory::plugin(
    "language.tsx",
    LanguageActivations::tsx,
));
static PYTHON_PLUGIN: SyncStatic<ManjaPluginDescriptorV1> = SyncStatic(DescriptorFactory::plugin(
    "language.python",
    LanguageActivations::python,
));
static YAML_PLUGIN: SyncStatic<ManjaPluginDescriptorV1> = SyncStatic(DescriptorFactory::plugin(
    "language.yaml",
    LanguageActivations::yaml,
));
static BASH_PLUGIN: SyncStatic<ManjaPluginDescriptorV1> = SyncStatic(DescriptorFactory::plugin(
    "language.bash",
    LanguageActivations::bash,
));
static JAVASCRIPT_PLUGIN: SyncStatic<ManjaPluginDescriptorV1> = SyncStatic(
    DescriptorFactory::plugin("language.javascript", LanguageActivations::javascript),
);
static CSS_PLUGIN: SyncStatic<ManjaPluginDescriptorV1> = SyncStatic(DescriptorFactory::plugin(
    "language.css",
    LanguageActivations::css,
));
static HTML_PLUGIN: SyncStatic<ManjaPluginDescriptorV1> = SyncStatic(DescriptorFactory::plugin(
    "language.html",
    LanguageActivations::html,
));

static LANGUAGE_DESCRIPTORS: SyncStatic<[&'static ManjaLanguageDescriptorV1; 13]> = SyncStatic([
    &RUST_LANGUAGE.0,
    &JSON_LANGUAGE.0,
    &MARKDOWN_LANGUAGE.0,
    &MARKDOWN_INLINE_LANGUAGE.0,
    &TOML_LANGUAGE.0,
    &TYPESCRIPT_LANGUAGE.0,
    &TSX_LANGUAGE.0,
    &PYTHON_LANGUAGE.0,
    &YAML_LANGUAGE.0,
    &BASH_LANGUAGE.0,
    &JAVASCRIPT_LANGUAGE.0,
    &CSS_LANGUAGE.0,
    &HTML_LANGUAGE.0,
]);
static USER_LANGUAGE_DESCRIPTORS: SyncStatic<[&'static ManjaLanguageDescriptorV1; 12]> =
    SyncStatic([
        &RUST_LANGUAGE.0,
        &JSON_LANGUAGE.0,
        &MARKDOWN_LANGUAGE.0,
        &TOML_LANGUAGE.0,
        &TYPESCRIPT_LANGUAGE.0,
        &TSX_LANGUAGE.0,
        &PYTHON_LANGUAGE.0,
        &YAML_LANGUAGE.0,
        &BASH_LANGUAGE.0,
        &JAVASCRIPT_LANGUAGE.0,
        &CSS_LANGUAGE.0,
        &HTML_LANGUAGE.0,
    ]);
static PLUGIN_DESCRIPTORS: SyncStatic<[&'static ManjaPluginDescriptorV1; 13]> = SyncStatic([
    &RUST_PLUGIN.0,
    &JSON_PLUGIN.0,
    &MARKDOWN_PLUGIN.0,
    &MARKDOWN_INLINE_PLUGIN.0,
    &TOML_PLUGIN.0,
    &TYPESCRIPT_PLUGIN.0,
    &TSX_PLUGIN.0,
    &PYTHON_PLUGIN.0,
    &YAML_PLUGIN.0,
    &BASH_PLUGIN.0,
    &JAVASCRIPT_PLUGIN.0,
    &CSS_PLUGIN.0,
    &HTML_PLUGIN.0,
]);

const HIDDEN_LANGUAGE_IDS: &[&str] = &["markdown_inline"];

use descriptor_factory::DescriptorFactory;
mod descriptor_factory;
use language_spec::LanguageSpec;
mod language_spec;
use language_activations::LanguageActivations;
mod language_activations;
use descriptor_reader::DescriptorReader;
mod descriptor_reader;
pub use builtin_language_plugins::BuiltinLanguagePlugins;
mod builtin_language_plugins;
pub use builtin_language_registry::BuiltinLanguageRegistry;
mod builtin_language_registry;

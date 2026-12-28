use crate::definition::{BracketPair, LanguageDefinition, LanguageRegistry, QuerySet, QuerySource};

const MIT: &str = "MIT";

const BRACKETS_C: &[BracketPair] = &[
    BracketPair {
        open: "(",
        close: ")",
    },
    BracketPair {
        open: "[",
        close: "]",
    },
    BracketPair {
        open: "{",
        close: "}",
    },
];
const BRACKETS_MARKDOWN: &[BracketPair] = &[
    BracketPair {
        open: "[",
        close: "]",
    },
    BracketPair {
        open: "(",
        close: ")",
    },
];
const BRACKETS_CURLY_SQUARE: &[BracketPair] = &[
    BracketPair {
        open: "{",
        close: "}",
    },
    BracketPair {
        open: "[",
        close: "]",
    },
];

const fn query(
    text: &'static str,
    upstream: &'static str,
    crate_version: &'static str,
    commit: &'static str,
    path: &'static str,
    license_file: &'static str,
) -> QuerySource {
    QuerySource {
        text,
        upstream,
        crate_version,
        commit,
        path,
        license: MIT,
        license_file,
    }
}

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
    highlights: Some(query(
        include_str!("../assets/queries/rust/highlights.scm"),
        RUST_UPSTREAM,
        RUST_VERSION,
        RUST_COMMIT,
        "queries/highlights.scm",
        RUST_LICENSE,
    )),
    injections: Some(query(
        include_str!("../assets/queries/rust/injections.scm"),
        RUST_UPSTREAM,
        RUST_VERSION,
        RUST_COMMIT,
        "queries/injections.scm",
        RUST_LICENSE,
    )),
    locals: None,
    tags: Some(query(
        include_str!("../assets/queries/rust/tags.scm"),
        RUST_UPSTREAM,
        RUST_VERSION,
        RUST_COMMIT,
        "queries/tags.scm",
        RUST_LICENSE,
    )),
};

const QUERIES_JSON: QuerySet = QuerySet {
    highlights: Some(query(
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
    highlights: Some(query(
        include_str!("../assets/queries/markdown/highlights.scm"),
        MD_UPSTREAM,
        MD_VERSION,
        MD_COMMIT,
        "tree-sitter-markdown/queries/highlights.scm",
        MD_LICENSE,
    )),
    injections: Some(query(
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
    highlights: Some(query(
        include_str!("../assets/queries/markdown_inline/highlights.scm"),
        MD_UPSTREAM,
        MD_VERSION,
        MD_COMMIT,
        "tree-sitter-markdown-inline/queries/highlights.scm",
        MD_LICENSE,
    )),
    injections: Some(query(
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
    highlights: Some(query(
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
    highlights: Some(query(
        include_str!("../assets/queries/typescript/highlights.scm"),
        TS_UPSTREAM,
        TS_VERSION,
        TS_COMMIT,
        "queries/highlights.scm",
        TS_LICENSE,
    )),
    injections: None,
    locals: Some(query(
        include_str!("../assets/queries/typescript/locals.scm"),
        TS_UPSTREAM,
        TS_VERSION,
        TS_COMMIT,
        "queries/locals.scm",
        TS_LICENSE,
    )),
    tags: Some(query(
        include_str!("../assets/queries/typescript/tags.scm"),
        TS_UPSTREAM,
        TS_VERSION,
        TS_COMMIT,
        "queries/tags.scm",
        TS_LICENSE,
    )),
};

const QUERIES_PYTHON: QuerySet = QuerySet {
    highlights: Some(query(
        include_str!("../assets/queries/python/highlights.scm"),
        PYTHON_UPSTREAM,
        PYTHON_VERSION,
        PYTHON_COMMIT,
        "queries/highlights.scm",
        PYTHON_LICENSE,
    )),
    injections: None,
    locals: None,
    tags: Some(query(
        include_str!("../assets/queries/python/tags.scm"),
        PYTHON_UPSTREAM,
        PYTHON_VERSION,
        PYTHON_COMMIT,
        "queries/tags.scm",
        PYTHON_LICENSE,
    )),
};

const QUERIES_YAML: QuerySet = QuerySet {
    highlights: Some(query(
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
    highlights: Some(query(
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
    highlights: Some(query(
        include_str!("../assets/queries/javascript/highlights.scm"),
        JS_UPSTREAM,
        JS_VERSION,
        JS_COMMIT,
        "queries/highlights.scm",
        JS_LICENSE,
    )),
    injections: Some(query(
        include_str!("../assets/queries/javascript/injections.scm"),
        JS_UPSTREAM,
        JS_VERSION,
        JS_COMMIT,
        "queries/injections.scm",
        JS_LICENSE,
    )),
    locals: Some(query(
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
    highlights: Some(query(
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
    highlights: Some(query(
        include_str!("../assets/queries/html/highlights.scm"),
        HTML_UPSTREAM,
        HTML_VERSION,
        HTML_COMMIT,
        "queries/highlights.scm",
        HTML_LICENSE,
    )),
    injections: Some(query(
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

/// Static built-in language definitions shipped with Manja.
pub const BUILTIN_DEFINITIONS: &[LanguageDefinition] = &[
    LanguageDefinition {
        id: "rust",
        name: "Rust",
        grammar: "rust",
        extensions: &["rs"],
        filenames: &[],
        line_comment: Some("//"),
        block_comment: Some(("/*", "*/")),
        brackets: BRACKETS_C,
        queries: QUERIES_RUST,
        hidden: false,
    },
    LanguageDefinition {
        id: "json",
        name: "JSON",
        grammar: "json",
        extensions: &["json", "jsonc"],
        filenames: &[],
        line_comment: None,
        block_comment: None,
        brackets: BRACKETS_CURLY_SQUARE,
        queries: QUERIES_JSON,
        hidden: false,
    },
    LanguageDefinition {
        id: "markdown",
        name: "Markdown",
        grammar: "markdown",
        extensions: &["md", "markdown", "mdown", "mkd"],
        filenames: &[],
        line_comment: None,
        block_comment: Some(("<!--", "-->")),
        brackets: BRACKETS_MARKDOWN,
        queries: QUERIES_MARKDOWN,
        hidden: false,
    },
    LanguageDefinition {
        id: "markdown_inline",
        name: "Markdown Inline",
        grammar: "markdown_inline",
        extensions: &[],
        filenames: &[],
        line_comment: None,
        block_comment: None,
        brackets: BRACKETS_MARKDOWN,
        queries: QUERIES_MARKDOWN_INLINE,
        hidden: true,
    },
    LanguageDefinition {
        id: "toml",
        name: "TOML",
        grammar: "toml",
        extensions: &["toml"],
        filenames: &["Cargo.toml", "Cargo.lock", "pyproject.toml"],
        line_comment: Some("#"),
        block_comment: None,
        brackets: BRACKETS_CURLY_SQUARE,
        queries: QUERIES_TOML,
        hidden: false,
    },
    LanguageDefinition {
        id: "typescript",
        name: "TypeScript",
        grammar: "typescript",
        extensions: &["ts", "mts", "cts"],
        filenames: &[],
        line_comment: Some("//"),
        block_comment: Some(("/*", "*/")),
        brackets: BRACKETS_C,
        queries: QUERIES_TYPESCRIPT,
        hidden: false,
    },
    LanguageDefinition {
        id: "tsx",
        name: "TSX",
        grammar: "tsx",
        extensions: &["tsx"],
        filenames: &[],
        line_comment: Some("//"),
        block_comment: Some(("/*", "*/")),
        brackets: BRACKETS_C,
        queries: QUERIES_TYPESCRIPT,
        hidden: false,
    },
    LanguageDefinition {
        id: "python",
        name: "Python",
        grammar: "python",
        extensions: &["py", "pyi", "pyw"],
        filenames: &[],
        line_comment: Some("#"),
        block_comment: None,
        brackets: BRACKETS_C,
        queries: QUERIES_PYTHON,
        hidden: false,
    },
    LanguageDefinition {
        id: "yaml",
        name: "YAML",
        grammar: "yaml",
        extensions: &["yaml", "yml"],
        filenames: &[],
        line_comment: Some("#"),
        block_comment: None,
        brackets: BRACKETS_CURLY_SQUARE,
        queries: QUERIES_YAML,
        hidden: false,
    },
    LanguageDefinition {
        id: "bash",
        name: "Bash",
        grammar: "bash",
        extensions: &["sh", "bash", "zsh", "ksh"],
        filenames: &[
            ".bashrc",
            ".bash_profile",
            ".bash_logout",
            ".profile",
            ".zshrc",
            ".zshenv",
        ],
        line_comment: Some("#"),
        block_comment: None,
        brackets: BRACKETS_C,
        queries: QUERIES_BASH,
        hidden: false,
    },
    LanguageDefinition {
        id: "javascript",
        name: "JavaScript",
        grammar: "javascript",
        extensions: &["js", "mjs", "cjs", "jsx"],
        filenames: &[],
        line_comment: Some("//"),
        block_comment: Some(("/*", "*/")),
        brackets: BRACKETS_C,
        queries: QUERIES_JAVASCRIPT,
        hidden: false,
    },
    LanguageDefinition {
        id: "css",
        name: "CSS",
        grammar: "css",
        extensions: &["css"],
        filenames: &[],
        line_comment: None,
        block_comment: Some(("/*", "*/")),
        brackets: BRACKETS_C,
        queries: QUERIES_CSS,
        hidden: false,
    },
    LanguageDefinition {
        id: "html",
        name: "HTML",
        grammar: "html",
        extensions: &["html", "htm", "xhtml"],
        filenames: &[],
        line_comment: None,
        block_comment: Some(("<!--", "-->")),
        brackets: &[],
        queries: QUERIES_HTML,
        hidden: false,
    },
];

/// Returns the process-wide built-in registry.
pub fn builtin_registry() -> &'static LanguageRegistry {
    static REGISTRY: std::sync::OnceLock<LanguageRegistry> = std::sync::OnceLock::new();
    REGISTRY.get_or_init(|| LanguageRegistry::new(BUILTIN_DEFINITIONS))
}

/// Looks up a built-in definition by identifier.
pub fn find_definition(id: &str) -> Option<&'static LanguageDefinition> {
    builtin_registry().get(id)
}

/// Detects a built-in language from a path.
pub fn detect_language(path: impl AsRef<std::path::Path>) -> Option<&'static LanguageDefinition> {
    builtin_registry().detect_path(path)
}

use std::collections::HashMap;
use std::ffi::c_void;
use std::path::Path;

use wrapper::{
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

struct DescriptorFactory;

impl DescriptorFactory {
    const fn text(value: &'static str) -> ManjaString {
        ManjaString::from_bytes(value.as_bytes())
    }

    const fn optional_text(value: Option<&'static str>) -> ManjaString {
        match value {
            Some(value) => Self::text(value),
            None => ManjaString::empty(),
        }
    }

    const fn query_text(value: Option<QuerySource>) -> ManjaString {
        match value {
            Some(value) => Self::text(value.text),
            None => ManjaString::empty(),
        }
    }

    const fn array_pointer<T>(values: &'static [T]) -> *const T {
        if values.is_empty() {
            std::ptr::null()
        } else {
            values.as_ptr()
        }
    }

    const fn plugin(
        plugin_id: &'static str,
        activate: unsafe extern "C" fn(*const ManjaHostApiV1) -> i32,
    ) -> ManjaPluginDescriptorV1 {
        let mut descriptor = ManjaPluginDescriptorV1::empty();
        descriptor.plugin_id = Self::text(plugin_id);
        descriptor.version = Self::text(env!("CARGO_PKG_VERSION"));
        descriptor.activate = Some(activate);
        descriptor.deactivate = Some(LanguageActivations::deactivate);
        descriptor
    }
}

struct LanguageSpec {
    id: &'static str,
    display_name: &'static str,
    extensions: &'static [ManjaString],
    filenames: &'static [ManjaString],
    line_comment: Option<&'static str>,
    block_comment: Option<(&'static str, &'static str)>,
    brackets: &'static [ManjaBracketPairV1],
    queries: QuerySet,
    get_grammar: unsafe extern "C" fn() -> *const c_void,
}

impl LanguageSpec {
    const fn into_descriptor(self) -> ManjaLanguageDescriptorV1 {
        let mut descriptor = ManjaLanguageDescriptorV1::empty();
        descriptor.id = DescriptorFactory::text(self.id);
        descriptor.display_name = DescriptorFactory::text(self.display_name);
        descriptor.extensions = DescriptorFactory::array_pointer(self.extensions);
        descriptor.extension_count = self.extensions.len();
        descriptor.filenames = DescriptorFactory::array_pointer(self.filenames);
        descriptor.filename_count = self.filenames.len();
        descriptor.line_comment = DescriptorFactory::optional_text(self.line_comment);
        let (block_start, block_end) = match self.block_comment {
            Some((start, end)) => (DescriptorFactory::text(start), DescriptorFactory::text(end)),
            None => (ManjaString::empty(), ManjaString::empty()),
        };
        descriptor.block_comment_start = block_start;
        descriptor.block_comment_end = block_end;
        descriptor.brackets = DescriptorFactory::array_pointer(self.brackets);
        descriptor.bracket_count = self.brackets.len();
        descriptor.highlights_query = DescriptorFactory::query_text(self.queries.highlights);
        descriptor.injections_query = DescriptorFactory::query_text(self.queries.injections);
        descriptor.locals_query = DescriptorFactory::query_text(self.queries.locals);
        descriptor.tags_query = DescriptorFactory::query_text(self.queries.tags);
        descriptor.grammar_abi_version = PluginAbi::GRAMMAR_ABI_VERSION;
        descriptor.get_grammar = Some(self.get_grammar);
        descriptor
    }
}

struct LanguageActivations;

impl LanguageActivations {
    /// # Safety
    ///
    /// `host` must be null or point to a valid host API struct for the duration
    /// of the call.
    unsafe fn activate(
        host: *const ManjaHostApiV1,
        language: &'static ManjaLanguageDescriptorV1,
    ) -> i32 {
        let Some(host) = (unsafe { host.as_ref() }) else {
            return ManjaStatus::INVALID_ARGUMENT;
        };
        if host.abi_major != PluginAbi::MAJOR
            || host.struct_size < std::mem::size_of::<ManjaHostApiV1>() as u32
        {
            return ManjaStatus::ABI_MISMATCH;
        }
        let Some(register_language) = host.register_language else {
            return ManjaStatus::UNSUPPORTED;
        };
        unsafe { register_language(host.host, std::ptr::from_ref(language)) }
    }

    unsafe extern "C" fn deactivate() -> i32 {
        ManjaStatus::OK
    }

    unsafe extern "C" fn rust(host: *const ManjaHostApiV1) -> i32 {
        unsafe { Self::activate(host, &RUST_LANGUAGE.0) }
    }

    unsafe extern "C" fn json(host: *const ManjaHostApiV1) -> i32 {
        unsafe { Self::activate(host, &JSON_LANGUAGE.0) }
    }

    unsafe extern "C" fn markdown(host: *const ManjaHostApiV1) -> i32 {
        unsafe { Self::activate(host, &MARKDOWN_LANGUAGE.0) }
    }

    unsafe extern "C" fn markdown_inline(host: *const ManjaHostApiV1) -> i32 {
        unsafe { Self::activate(host, &MARKDOWN_INLINE_LANGUAGE.0) }
    }

    unsafe extern "C" fn toml(host: *const ManjaHostApiV1) -> i32 {
        unsafe { Self::activate(host, &TOML_LANGUAGE.0) }
    }

    unsafe extern "C" fn typescript(host: *const ManjaHostApiV1) -> i32 {
        unsafe { Self::activate(host, &TYPESCRIPT_LANGUAGE.0) }
    }

    unsafe extern "C" fn tsx(host: *const ManjaHostApiV1) -> i32 {
        unsafe { Self::activate(host, &TSX_LANGUAGE.0) }
    }

    unsafe extern "C" fn python(host: *const ManjaHostApiV1) -> i32 {
        unsafe { Self::activate(host, &PYTHON_LANGUAGE.0) }
    }

    unsafe extern "C" fn yaml(host: *const ManjaHostApiV1) -> i32 {
        unsafe { Self::activate(host, &YAML_LANGUAGE.0) }
    }

    unsafe extern "C" fn bash(host: *const ManjaHostApiV1) -> i32 {
        unsafe { Self::activate(host, &BASH_LANGUAGE.0) }
    }

    unsafe extern "C" fn javascript(host: *const ManjaHostApiV1) -> i32 {
        unsafe { Self::activate(host, &JAVASCRIPT_LANGUAGE.0) }
    }

    unsafe extern "C" fn css(host: *const ManjaHostApiV1) -> i32 {
        unsafe { Self::activate(host, &CSS_LANGUAGE.0) }
    }

    unsafe extern "C" fn html(host: *const ManjaHostApiV1) -> i32 {
        unsafe { Self::activate(host, &HTML_LANGUAGE.0) }
    }
}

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

struct DescriptorReader<'a>(&'a ManjaLanguageDescriptorV1);

impl<'a> DescriptorReader<'a> {
    const fn new(descriptor: &'a ManjaLanguageDescriptorV1) -> Self {
        Self(descriptor)
    }

    fn id(&self) -> &'a str {
        self.0.id.to_str().unwrap_or("")
    }

    fn extensions(&self) -> &'a [ManjaString] {
        // SAFETY: Built-in descriptors point at immutable static arrays of
        // ManjaString for the process lifetime.
        unsafe { Self::string_slice(self.0.extensions, self.0.extension_count) }
    }

    fn filenames(&self) -> &'a [ManjaString] {
        // SAFETY: Built-in descriptors point at immutable static arrays of
        // ManjaString for the process lifetime.
        unsafe { Self::string_slice(self.0.filenames, self.0.filename_count) }
    }

    unsafe fn string_slice<'b>(pointer: *const ManjaString, count: usize) -> &'b [ManjaString] {
        if count == 0 || pointer.is_null() {
            return &[];
        }
        // SAFETY: Callers guarantee `pointer` refers to `count` initialized
        // ManjaString values that outlive `'b`.
        unsafe { std::slice::from_raw_parts(pointer, count) }
    }

    fn matches_path(&self, path: impl AsRef<Path>) -> bool {
        let path = path.as_ref();
        if let Some(name) = path.file_name().and_then(|name| name.to_str()) {
            let lower = name.to_ascii_lowercase();
            if self
                .filenames()
                .iter()
                .filter_map(ManjaString::to_str)
                .any(|candidate| candidate.eq_ignore_ascii_case(&lower))
            {
                return true;
            }
        }
        path.extension()
            .and_then(|extension| extension.to_str())
            .map(|extension| extension.to_ascii_lowercase())
            .is_some_and(|extension| {
                self.extensions()
                    .iter()
                    .filter_map(ManjaString::to_str)
                    .any(|candidate| candidate.eq_ignore_ascii_case(&extension))
            })
    }
}

/// Static built-in language plugins and lookup helpers.
///
/// This type has no instances and no global mutable state. All descriptor data
/// is immutable static memory valid for the process lifetime.
pub struct BuiltinLanguagePlugins;

impl BuiltinLanguagePlugins {
    /// Every built-in language plugin descriptor, including the hidden
    /// `markdown_inline` injection language, in stable order.
    #[must_use]
    pub const fn descriptors() -> &'static [&'static ManjaPluginDescriptorV1] {
        &PLUGIN_DESCRIPTORS.0
    }

    /// Alias for [`Self::descriptors`].
    #[must_use]
    pub const fn plugins() -> &'static [&'static ManjaPluginDescriptorV1] {
        Self::descriptors()
    }

    /// Every built-in language descriptor, including hidden injection-only
    /// languages, in the same order as [`Self::descriptors`].
    #[must_use]
    pub const fn languages() -> &'static [&'static ManjaLanguageDescriptorV1] {
        &LANGUAGE_DESCRIPTORS.0
    }

    /// Language descriptors suitable for user selection and extension-based
    /// detection: everything except hidden injection-only languages such as
    /// `markdown_inline`.
    #[must_use]
    pub const fn user_languages() -> &'static [&'static ManjaLanguageDescriptorV1] {
        &USER_LANGUAGE_DESCRIPTORS.0
    }

    /// Language IDs that exist only as injection targets and should not appear
    /// in user-facing language pickers.
    #[must_use]
    pub const fn hidden_language_ids() -> &'static [&'static str] {
        HIDDEN_LANGUAGE_IDS
    }

    /// Returns true when `language_id` names a hidden injection-only language.
    #[must_use]
    pub fn is_hidden(language_id: &str) -> bool {
        let trimmed = language_id.trim();
        HIDDEN_LANGUAGE_IDS
            .iter()
            .any(|id| id.eq_ignore_ascii_case(trimmed))
    }

    /// Finds a plugin descriptor by plugin ID (`language.<id>`),
    /// case-insensitively.
    #[must_use]
    pub fn find_plugin(plugin_id: &str) -> Option<&'static ManjaPluginDescriptorV1> {
        let trimmed = plugin_id.trim();
        Self::descriptors().iter().copied().find(|plugin| {
            plugin
                .plugin_id
                .to_str()
                .is_some_and(|id| id.eq_ignore_ascii_case(trimmed))
        })
    }

    /// Finds a language descriptor by ID, case-insensitively.
    #[must_use]
    pub fn find_language(language_id: &str) -> Option<&'static ManjaLanguageDescriptorV1> {
        let trimmed = language_id.trim();
        Self::languages().iter().copied().find(|language| {
            DescriptorReader::new(language)
                .id()
                .eq_ignore_ascii_case(trimmed)
        })
    }

    /// Finds a non-hidden language by extension, with or without a leading
    /// dot, case-insensitively.
    #[must_use]
    pub fn find_by_extension(extension: &str) -> Option<&'static ManjaLanguageDescriptorV1> {
        let extension = extension
            .trim()
            .trim_start_matches('.')
            .to_ascii_lowercase();
        Self::user_languages().iter().copied().find(|language| {
            DescriptorReader::new(language)
                .extensions()
                .iter()
                .filter_map(ManjaString::to_str)
                .any(|candidate| candidate.eq_ignore_ascii_case(&extension))
        })
    }

    /// Finds a non-hidden language by exact file name, case-insensitively.
    #[must_use]
    pub fn find_by_filename(filename: &str) -> Option<&'static ManjaLanguageDescriptorV1> {
        let filename = filename.trim().to_ascii_lowercase();
        Self::user_languages().iter().copied().find(|language| {
            DescriptorReader::new(language)
                .filenames()
                .iter()
                .filter_map(ManjaString::to_str)
                .any(|candidate| candidate.eq_ignore_ascii_case(&filename))
        })
    }

    /// Resolves a path by exact file name first, then by extension.
    #[must_use]
    pub fn detect_path(path: impl AsRef<Path>) -> Option<&'static ManjaLanguageDescriptorV1> {
        let path = path.as_ref();
        if let Some(name) = path.file_name().and_then(|name| name.to_str())
            && let Some(language) = Self::find_by_filename(name)
        {
            return Some(language);
        }
        let extension = path.extension()?.to_str()?;
        Self::find_by_extension(extension)
    }

    /// Returns true when `path` matches the named built-in language's
    /// extensions or file names.
    #[must_use]
    pub fn matches_path(language_id: &str, path: impl AsRef<Path>) -> bool {
        Self::find_language(language_id)
            .is_some_and(|language| DescriptorReader::new(language).matches_path(path))
    }

    /// Returns the Rust-side query provenance record for a built-in language.
    #[must_use]
    pub fn query_sources(language_id: &str) -> Option<QuerySet> {
        let lower = language_id.trim().to_ascii_lowercase();
        match lower.as_str() {
            "rust" => Some(QUERIES_RUST),
            "json" => Some(QUERIES_JSON),
            "markdown" => Some(QUERIES_MARKDOWN),
            "markdown_inline" => Some(QUERIES_MARKDOWN_INLINE),
            "toml" => Some(QUERIES_TOML),
            "typescript" | "tsx" => Some(QUERIES_TYPESCRIPT),
            "python" => Some(QUERIES_PYTHON),
            "yaml" => Some(QUERIES_YAML),
            "bash" => Some(QUERIES_BASH),
            "javascript" => Some(QUERIES_JAVASCRIPT),
            "css" => Some(QUERIES_CSS),
            "html" => Some(QUERIES_HTML),
            _ => None,
        }
    }
}

/// Owned index over the static built-in language descriptors.
///
/// Build one per runtime instance when map-based lookup is wanted. Hidden
/// languages are indexed by ID but never by extension or file name.
pub struct BuiltinLanguageRegistry {
    by_id: HashMap<&'static str, &'static ManjaLanguageDescriptorV1>,
    by_extension: HashMap<&'static str, &'static ManjaLanguageDescriptorV1>,
    by_filename: HashMap<String, &'static ManjaLanguageDescriptorV1>,
}

impl BuiltinLanguageRegistry {
    /// Builds an index over [`BuiltinLanguagePlugins::languages`].
    #[must_use]
    pub fn new() -> Self {
        let mut by_id = HashMap::new();
        let mut by_extension = HashMap::new();
        let mut by_filename = HashMap::new();
        for language in BuiltinLanguagePlugins::languages() {
            let reader = DescriptorReader::new(language);
            let id = reader.id();
            by_id.entry(id).or_insert(*language);
            if BuiltinLanguagePlugins::is_hidden(id) {
                continue;
            }
            for extension in reader.extensions() {
                if let Some(extension) = extension.to_str() {
                    by_extension.entry(extension).or_insert(*language);
                }
            }
            for filename in reader.filenames() {
                if let Some(filename) = filename.to_str() {
                    by_filename
                        .entry(filename.to_ascii_lowercase())
                        .or_insert(*language);
                }
            }
        }
        Self {
            by_id,
            by_extension,
            by_filename,
        }
    }

    /// All built-in language descriptors, including hidden languages.
    #[must_use]
    pub fn languages(&self) -> &'static [&'static ManjaLanguageDescriptorV1] {
        BuiltinLanguagePlugins::languages()
    }

    /// Looks up a descriptor by identifier, case-insensitively.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&'static ManjaLanguageDescriptorV1> {
        let lower = id.trim().to_ascii_lowercase();
        self.by_id.get(lower.as_str()).copied()
    }

    /// Looks up a descriptor by extension (with or without a leading dot),
    /// case-insensitively. Hidden languages are never returned.
    #[must_use]
    pub fn find_by_extension(&self, extension: &str) -> Option<&'static ManjaLanguageDescriptorV1> {
        let lower = extension
            .trim()
            .trim_start_matches('.')
            .to_ascii_lowercase();
        self.by_extension.get(lower.as_str()).copied()
    }

    /// Looks up a descriptor by exact file name, case-insensitively. Hidden
    /// languages are never returned.
    #[must_use]
    pub fn find_by_filename(&self, filename: &str) -> Option<&'static ManjaLanguageDescriptorV1> {
        let lower = filename.trim().to_ascii_lowercase();
        self.by_filename.get(&lower).copied()
    }

    /// Resolves a path by exact file name first, then by extension.
    #[must_use]
    pub fn detect_path(
        &self,
        path: impl AsRef<Path>,
    ) -> Option<&'static ManjaLanguageDescriptorV1> {
        let path = path.as_ref();
        if let Some(name) = path.file_name().and_then(|name| name.to_str())
            && let Some(language) = self.find_by_filename(name)
        {
            return Some(language);
        }
        let extension = path.extension()?.to_str()?;
        self.find_by_extension(extension)
    }
}

impl Default for BuiltinLanguageRegistry {
    fn default() -> Self {
        Self::new()
    }
}

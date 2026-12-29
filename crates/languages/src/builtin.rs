use std::collections::HashMap;
use std::ffi::c_void;
use std::path::Path;

use abi::{
    ManjaBracketPairV1, ManjaHostApiV1, ManjaLanguageDescriptorV1, ManjaPluginDescriptorV1,
    ManjaStatus, ManjaString, PluginAbi,
};

use crate::consts::*;
use crate::definition::{QuerySet, QuerySource};
use crate::grammar::GrammarCallbacks;

mod types;
use types::SyncStatic;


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

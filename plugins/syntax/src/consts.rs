//! Crate-level constants.

use crate::folds::IndentationFolds;
use crate::highlight::HighlightBuilder;
use crate::plugin::SyntaxPlugin;
use crate::session::ParserDriver;

/// Version of this crate, exported in the plugin descriptor.
pub(crate) const PLUGIN_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Standard semantic capture names understood by `tree-sitter-highlight`.
pub(crate) const STANDARD_HIGHLIGHT_NAMES: &[&str] = &[
    "attribute",
    "boolean",
    "carriage-return",
    "comment",
    "comment.documentation",
    "constant",
    "constant.builtin",
    "constructor",
    "constructor.builtin",
    "embedded",
    "error",
    "escape",
    "function",
    "function.builtin",
    "function.method",
    "keyword",
    "markup",
    "markup.bold",
    "markup.heading",
    "markup.italic",
    "markup.link",
    "markup.link.url",
    "markup.list",
    "markup.list.checked",
    "markup.list.numbered",
    "markup.list.unchecked",
    "markup.list.unnumbered",
    "markup.quote",
    "markup.raw",
    "markup.raw.block",
    "markup.raw.inline",
    "markup.strikethrough",
    "module",
    "number",
    "operator",
    "property",
    "property.builtin",
    "punctuation",
    "punctuation.bracket",
    "punctuation.delimiter",
    "punctuation.special",
    "string",
    "string.escape",
    "string.regexp",
    "string.special",
    "string.special.symbol",
    "tag",
    "type",
    "type.builtin",
    "variable",
    "variable.builtin",
    "variable.member",
    "variable.parameter",
];

impl SyntaxPlugin {
    /// Stable plugin identifier exported in the plugin descriptor.
    pub const ID: &'static str = "syntax.tree-sitter";
}

impl ParserDriver {
    pub(crate) const PARSE_CHUNK_BYTES: usize = 4096;
}

impl HighlightBuilder {
    pub(crate) const MAX_INJECTION_DEPTH: usize = 8;
}

impl IndentationFolds {
    pub(crate) const SCAN_CHUNK: usize = 4096;
}

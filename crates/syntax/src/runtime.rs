use std::mem::size_of;
use std::sync::Arc;

use abi::{ManjaLanguageDescriptorV1, PluginAbi};
use tree_sitter::{Language, Query, QueryError};
use tree_sitter_highlight::HighlightConfiguration;

use crate::SyntaxError;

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

/// Owned, validated grammar handle loaded from a host language descriptor.
pub(crate) struct GrammarHandle {
    language: Language,
}

impl GrammarHandle {
    /// Loads the grammar pointer advertised by `descriptor`.
    ///
    /// The host contract specifies that `get_grammar` returns a borrowed
    /// `TSLanguage` pointer valid for the process lifetime. This method
    /// validates that the pointer is present, non-null, and reports the
    /// required tree-sitter grammar ABI before wrapping it in a
    /// [`Language`].
    pub(crate) fn load(descriptor: &ManjaLanguageDescriptorV1) -> Result<Self, SyntaxError> {
        let language_id = descriptor
            .id
            .to_str()
            .filter(|id| !id.is_empty())
            .ok_or_else(|| {
                SyntaxError::InvalidDescriptor("language id must be non-empty UTF-8".into())
            })?
            .to_owned();
        let declared = PluginAbi::GRAMMAR_ABI_VERSION;
        if descriptor.grammar_abi_version != declared {
            return Err(SyntaxError::InvalidDescriptor(format!(
                "language `{language_id}` descriptor grammar_abi_version {} does not match {declared}",
                descriptor.grammar_abi_version
            )));
        }
        let get_grammar =
            descriptor
                .get_grammar
                .ok_or_else(|| SyntaxError::GrammarUnavailable {
                    language: language_id.clone(),
                    message: "descriptor has no get_grammar function".into(),
                })?;
        // SAFETY: the host descriptor contract guarantees `get_grammar`
        // returns a borrowed `TSLanguage` pointer that stays valid for the
        // process lifetime.
        let raw = unsafe { get_grammar() };
        if raw.is_null() {
            return Err(SyntaxError::GrammarUnavailable {
                language: language_id,
                message: "get_grammar returned null".into(),
            });
        }
        // SAFETY: `raw` is non-null and points to a borrowed static grammar
        // supplied by a tree-sitter grammar library.
        let language = unsafe { Language::from_raw(raw.cast::<tree_sitter::ffi::TSLanguage>()) };
        let actual = language.abi_version();
        let minimum = tree_sitter::MIN_COMPATIBLE_LANGUAGE_VERSION;
        let maximum = tree_sitter::LANGUAGE_VERSION;
        if !(minimum..=maximum).contains(&actual) {
            return Err(SyntaxError::GrammarAbiMismatch {
                language: language_id,
                minimum: minimum as u32,
                maximum: maximum as u32,
                actual: actual as u32,
            });
        }
        Ok(Self { language })
    }

    /// Returns the borrowed tree-sitter language.
    pub(crate) fn language(&self) -> &Language {
        &self.language
    }

    /// Consumes the handle and returns the tree-sitter language.
    pub(crate) fn into_language(self) -> Language {
        self.language
    }
}

/// Resolves injected language identifiers to compiled runtimes.
///
/// The FFI service resolves through the host's `find_language` callback; the
/// pure-Rust API uses [`EmptyResolver`] so it never depends on a static
/// registry.
pub(crate) trait RuntimeResolver: Send + Sync {
    /// Returns the compiled runtime for `language_id`, when available.
    fn resolve(&self, language_id: &str) -> Option<Arc<LanguageRuntime>>;
}

pub(crate) use language_runtime::LanguageRuntime;
mod language_runtime;
pub(crate) use empty_resolver::EmptyResolver;
mod empty_resolver;

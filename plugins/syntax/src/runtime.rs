use std::mem::size_of;
use std::sync::Arc;

use abi::{ManjaLanguageDescriptorV1, PluginAbi};
use tree_sitter::{Language, Query, QueryError};
use tree_sitter_highlight::HighlightConfiguration;

use crate::SyntaxError;

pub(crate) use language::LanguageRuntime;
mod language;
pub(crate) use empty::EmptyResolver;
mod empty;

#[cfg(test)]
#[path = "../tests/runtime.rs"]
mod tests;

/// Owned, validated grammar handle loaded from a host language descriptor.
pub(crate) struct GrammarHandle {
    language: Language,
}

impl GrammarHandle {
    /// Wraps a validated tree-sitter grammar.
    pub(crate) fn new(language: Language) -> Self {
        Self { language }
    }

    #[allow(dead_code)]
    /// Releases the owned grammar handle.
    pub(crate) fn destroy(self) {
        let Self { language } = self;
        drop(language);
    }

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
        Ok(Self::new(language))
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
/// The FFI service resolves through the language catalog descriptors passed to
/// session creation; the pure-Rust API uses [`EmptyResolver`] so it never
/// depends on a static registry.
pub(crate) trait RuntimeResolver: Send + Sync {
    /// Returns the compiled runtime for `language_id`, when available.
    fn resolve(&self, language_id: &str) -> Option<Arc<LanguageRuntime>>;
}

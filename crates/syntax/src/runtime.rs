use std::mem::size_of;
use std::sync::Arc;

use tree_sitter::{Language, Query, QueryError};
use tree_sitter_highlight::HighlightConfiguration;
use wrapper::{ManjaLanguageDescriptorV1, PluginAbi};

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

/// Compiled, immutable runtime for one language descriptor.
pub(crate) struct LanguageRuntime {
    pub(crate) id: String,
    pub(crate) language: Language,
    #[allow(dead_code)]
    pub(crate) highlight_config: HighlightConfiguration,
    pub(crate) highlight_query: Option<Query>,
    pub(crate) injection_query: Option<Query>,
    pub(crate) tags_query: Option<Query>,
}

impl LanguageRuntime {
    /// Copies and validates a host-owned language descriptor through its raw
    /// pointer, then compiles its queries.
    pub(crate) fn from_descriptor_ptr(
        pointer: *const ManjaLanguageDescriptorV1,
    ) -> Result<Self, SyntaxError> {
        if pointer.is_null() {
            return Err(SyntaxError::InvalidDescriptor(
                "language descriptor pointer is null".into(),
            ));
        }
        // Read only the leading `struct_size` field first so a shorter older
        // layout is rejected before the full V1 structure is copied.
        // SAFETY: the host guarantees `pointer` is valid for reads.
        let struct_size = unsafe { std::ptr::addr_of!((*pointer).struct_size).read() };
        if struct_size < size_of::<ManjaLanguageDescriptorV1>() as u32 {
            return Err(SyntaxError::InvalidDescriptor(format!(
                "language descriptor struct_size {struct_size} is smaller than {}",
                size_of::<ManjaLanguageDescriptorV1>()
            )));
        }
        // SAFETY: `struct_size` covers the complete V1 layout.
        let descriptor = unsafe { *pointer };
        Self::from_descriptor(&descriptor)
    }

    /// Validates a host language descriptor and compiles all query sources.
    pub(crate) fn from_descriptor(
        descriptor: &ManjaLanguageDescriptorV1,
    ) -> Result<Self, SyntaxError> {
        if descriptor.struct_size < size_of::<ManjaLanguageDescriptorV1>() as u32 {
            return Err(SyntaxError::InvalidDescriptor(format!(
                "language descriptor struct_size {} is smaller than {}",
                descriptor.struct_size,
                size_of::<ManjaLanguageDescriptorV1>()
            )));
        }
        if descriptor.abi_major != PluginAbi::MAJOR {
            return Err(SyntaxError::DescriptorAbiMismatch {
                expected: PluginAbi::MAJOR,
                actual: descriptor.abi_major,
            });
        }
        let id = descriptor
            .id
            .to_str()
            .filter(|id| !id.is_empty())
            .ok_or_else(|| {
                SyntaxError::InvalidDescriptor("language id must be non-empty UTF-8".into())
            })?
            .to_owned();

        let highlights = Self::query_text(descriptor.highlights_query, "highlights")?;
        let injections = Self::query_text(descriptor.injections_query, "injections")?;
        let locals = Self::query_text(descriptor.locals_query, "locals")?;
        let tags = Self::query_text(descriptor.tags_query, "tags")?;

        let grammar = GrammarHandle::load(descriptor)?;
        let highlight_query = Self::compile_query(&id, "highlights", &highlights, &grammar)?;
        let injection_query = Self::compile_query(&id, "injections", &injections, &grammar)?;
        let tags_query = if tags.is_empty() {
            None
        } else {
            Query::new(grammar.language(), &tags).ok()
        };
        let mut highlight_config = HighlightConfiguration::new(
            grammar.language().clone(),
            id.clone(),
            &highlights,
            &injections,
            &locals,
        )
        .map_err(|error| Self::query_error(&id, "tree-sitter-highlight", error))?;
        highlight_config.configure(STANDARD_HIGHLIGHT_NAMES);

        Ok(Self {
            id,
            language: grammar.into_language(),
            highlight_config,
            highlight_query,
            injection_query,
            tags_query,
        })
    }

    fn query_text(value: wrapper::ManjaString, kind: &'static str) -> Result<String, SyntaxError> {
        value.to_str().map(str::to_owned).ok_or_else(|| {
            SyntaxError::InvalidDescriptor(format!("{kind} query is not valid UTF-8"))
        })
    }

    fn compile_query(
        language_id: &str,
        kind: &'static str,
        source: &str,
        grammar: &GrammarHandle,
    ) -> Result<Option<Query>, SyntaxError> {
        if source.is_empty() {
            return Ok(None);
        }
        Query::new(grammar.language(), source)
            .map(Some)
            .map_err(|error| Self::query_error(language_id, kind, error))
    }

    fn query_error(language: &str, kind: &'static str, error: QueryError) -> SyntaxError {
        SyntaxError::Query {
            language: language.to_owned(),
            kind,
            message: format!(
                "{} at row {}, column {} (offset {})",
                error.message, error.row, error.column, error.offset
            ),
        }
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

/// Resolver used by the pure-Rust API when no host language registry exists.
pub(crate) struct EmptyResolver;

impl RuntimeResolver for EmptyResolver {
    fn resolve(&self, _language_id: &str) -> Option<Arc<LanguageRuntime>> {
        None
    }
}

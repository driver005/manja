use super::*;

use crate::consts::STANDARD_HIGHLIGHT_NAMES;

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
    /// Creates a compiled runtime from its validated fields.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        id: String,
        language: Language,
        highlight_config: HighlightConfiguration,
        highlight_query: Option<Query>,
        injection_query: Option<Query>,
        tags_query: Option<Query>,
    ) -> Self {
        Self {
            id,
            language,
            highlight_config,
            highlight_query,
            injection_query,
            tags_query,
        }
    }

    #[allow(dead_code)]
    /// Releases all compiled grammar and query resources.
    pub(crate) fn destroy(self) {
        let Self {
            id,
            language,
            highlight_config,
            highlight_query,
            injection_query,
            tags_query,
        } = self;
        drop(id);
        drop(language);
        drop(highlight_config);
        drop(highlight_query);
        drop(injection_query);
        drop(tags_query);
    }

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

        Ok(Self::new(
            id,
            grammar.into_language(),
            highlight_config,
            highlight_query,
            injection_query,
            tags_query,
        ))
    }

    pub(super) fn query_text(
        value: abi::ManjaString,
        kind: &'static str,
    ) -> Result<String, SyntaxError> {
        value.to_str().map(str::to_owned).ok_or_else(|| {
            SyntaxError::InvalidDescriptor(format!("{kind} query is not valid UTF-8"))
        })
    }

    pub(super) fn compile_query(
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

    pub(super) fn query_error(
        language: &str,
        kind: &'static str,
        error: QueryError,
    ) -> SyntaxError {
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

use super::*;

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

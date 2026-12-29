use super::*;

/// Owned index over the static built-in language descriptors.
///
/// Build one per runtime instance when map-based lookup is wanted. Hidden
/// languages are indexed by ID but never by extension or file name.
pub struct BuiltinLanguageRegistry {
    pub(super) by_id: HashMap<&'static str, &'static ManjaLanguageDescriptorV1>,
    pub(super) by_extension: HashMap<&'static str, &'static ManjaLanguageDescriptorV1>,
    pub(super) by_filename: HashMap<String, &'static ManjaLanguageDescriptorV1>,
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

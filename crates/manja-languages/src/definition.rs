use std::collections::HashMap;
use std::path::Path;

/// A bracket pair that editors may use for matching, selection, and
/// auto-closing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BracketPair {
    /// Opening delimiter.
    pub open: &'static str,
    /// Closing delimiter.
    pub close: &'static str,
}

/// One bundled tree-sitter query file together with its upstream provenance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuerySource {
    /// Bundled query text, included from `assets/queries/`.
    pub text: &'static str,
    /// Upstream repository URL.
    pub upstream: &'static str,
    /// Upstream crate name and exact version used to obtain the file.
    pub crate_version: &'static str,
    /// Upstream git commit recorded by the crate's `.cargo_vcs_info.json`.
    pub commit: &'static str,
    /// Path to the query inside the upstream crate.
    pub path: &'static str,
    /// SPDX license identifier of the query file.
    pub license: &'static str,
    /// Local bundled license notice, relative to this crate's root.
    pub license_file: &'static str,
}

/// Query sources associated with a language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuerySet {
    /// Syntax highlighting query.
    pub highlights: Option<QuerySource>,
    /// Language injection query.
    pub injections: Option<QuerySource>,
    /// Local variable / scope query.
    pub locals: Option<QuerySource>,
    /// Symbol tags query used for outline extraction.
    pub tags: Option<QuerySource>,
}

impl QuerySet {
    /// Empty query set.
    pub const EMPTY: QuerySet = QuerySet {
        highlights: None,
        injections: None,
        locals: None,
        tags: None,
    };
}

/// A complete, data-only description of one language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LanguageDefinition {
    /// Stable lower-case identifier (for example `rust` or `markdown_inline`).
    pub id: &'static str,
    /// Human-readable display name.
    pub name: &'static str,
    /// Grammar key resolved by `manja-syntax` to an official grammar crate.
    pub grammar: &'static str,
    /// File extensions without a leading dot, lower-case.
    pub extensions: &'static [&'static str],
    /// Exact file names associated with the language.
    pub filenames: &'static [&'static str],
    /// Line comment prefix, if the language has one.
    pub line_comment: Option<&'static str>,
    /// Block comment delimiters `(start, end)`, if the language has them.
    pub block_comment: Option<(&'static str, &'static str)>,
    /// Bracket pairs recognized by the language.
    pub brackets: &'static [BracketPair],
    /// Bundled query sources.
    pub queries: QuerySet,
    /// Whether this language exists only as an injection target and should not
    /// appear in user-facing language pickers.
    pub hidden: bool,
}

impl LanguageDefinition {
    /// Returns true if `path` has this language's extension or file name.
    pub fn matches_path(&self, path: impl AsRef<Path>) -> bool {
        let path = path.as_ref();
        if let Some(name) = path.file_name().and_then(|name| name.to_str()) {
            let lower = name.to_ascii_lowercase();
            if self
                .filenames
                .iter()
                .any(|candidate| candidate.eq_ignore_ascii_case(&lower))
            {
                return true;
            }
        }
        path.extension()
            .and_then(|extension| extension.to_str())
            .map(|extension| extension.to_ascii_lowercase())
            .is_some_and(|extension| self.extensions.contains(&extension.as_str()))
    }
}

/// Index over a static slice of language definitions.
#[derive(Debug)]
pub struct LanguageRegistry {
    definitions: &'static [LanguageDefinition],
    by_id: HashMap<&'static str, &'static LanguageDefinition>,
    by_extension: HashMap<&'static str, &'static LanguageDefinition>,
    by_filename: HashMap<String, &'static LanguageDefinition>,
}

impl LanguageRegistry {
    /// Builds a registry from a static definition slice.
    ///
    /// Later definitions with the same identifier or extension do not replace
    /// earlier ones.
    pub fn new(definitions: &'static [LanguageDefinition]) -> Self {
        let mut by_id = HashMap::new();
        let mut by_extension = HashMap::new();
        let mut by_filename = HashMap::new();
        for definition in definitions {
            by_id.entry(definition.id).or_insert(definition);
            if definition.hidden {
                continue;
            }
            for extension in definition.extensions {
                by_extension.entry(*extension).or_insert(definition);
            }
            for filename in definition.filenames {
                by_filename
                    .entry(filename.to_ascii_lowercase())
                    .or_insert(definition);
            }
        }
        Self {
            definitions,
            by_id,
            by_extension,
            by_filename,
        }
    }

    /// All registered definitions, including hidden injection-only languages.
    pub fn definitions(&self) -> &'static [LanguageDefinition] {
        self.definitions
    }

    /// Looks up a definition by identifier, case-insensitively.
    pub fn get(&self, id: &str) -> Option<&'static LanguageDefinition> {
        let lower = id.trim().to_ascii_lowercase();
        self.by_id.get(lower.as_str()).copied()
    }

    /// Looks up a definition by extension (with or without a leading dot),
    /// case-insensitively. Hidden languages are never returned.
    pub fn find_by_extension(&self, extension: &str) -> Option<&'static LanguageDefinition> {
        let lower = extension
            .trim()
            .trim_start_matches('.')
            .to_ascii_lowercase();
        self.by_extension.get(lower.as_str()).copied()
    }

    /// Looks up a definition by exact file name, case-insensitively.
    pub fn find_by_filename(&self, filename: &str) -> Option<&'static LanguageDefinition> {
        let lower = filename.trim().to_ascii_lowercase();
        self.by_filename.get(&lower).copied()
    }

    /// Resolves a path by exact file name first, then by extension.
    pub fn detect_path(&self, path: impl AsRef<Path>) -> Option<&'static LanguageDefinition> {
        let path = path.as_ref();
        if let Some(name) = path.file_name().and_then(|name| name.to_str())
            && let Some(definition) = self.find_by_filename(name)
        {
            return Some(definition);
        }
        let extension = path.extension()?.to_str()?;
        self.find_by_extension(extension)
    }
}

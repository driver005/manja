use std::path::{Path, PathBuf};

use crate::error::RuntimeError;

use super::parser::ManifestParser;
use super::version::VersionCheck;
use super::{ActivationPolicy, PluginKind};

/// Validated `plugin.toml` contents.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginManifest {
    /// Path to the manifest file when parsed from disk.
    pub source_path: Option<PathBuf>,
    /// Stable plugin identifier.
    pub id: String,
    /// Plugin version (semver).
    pub version: String,
    /// Host plugin API version (`major`, `major.minor`, or semver).
    pub api_version: String,
    /// Declared plugin role.
    pub kind: PluginKind,
    /// Dynamic library entry path, already resolved relative to the manifest.
    pub entry: Option<PathBuf>,
    /// Activation policy.
    pub activation: ActivationPolicy,
    /// Plugin identifiers that must activate first.
    pub dependencies: Vec<String>,
    /// Optional plugin-specific extension tags.
    pub extensions: Vec<String>,
}

impl PluginManifest {
    /// Creates a manifest with default activation, dependencies, and extensions.
    pub fn new(
        id: impl Into<String>,
        version: impl Into<String>,
        api_version: impl Into<String>,
        kind: PluginKind,
    ) -> Self {
        Self {
            source_path: None,
            id: id.into(),
            version: version.into(),
            api_version: api_version.into(),
            kind,
            entry: None,
            activation: ActivationPolicy::Explicit,
            dependencies: Vec::new(),
            extensions: Vec::new(),
        }
    }

    /// Consumes the manifest and releases its owned strings and paths.
    pub fn destroy(mut self) {
        self.source_path = None;
        self.entry = None;
        self.id.clear();
        self.version.clear();
        self.api_version.clear();
        self.dependencies.clear();
        self.extensions.clear();
    }

    /// Parses manifest text without touching the filesystem or loading code.
    pub fn parse_str(text: &str, source_path: Option<&Path>) -> Result<Self, RuntimeError> {
        let path = source_path.map_or_else(|| PathBuf::from("<memory>"), Path::to_path_buf);
        let parser = ManifestParser::new(text, source_path);
        let parsed = parser
            .parse()
            .and_then(|values| parser.build(values))
            .map_err(|message| RuntimeError::Manifest { path, message })?;
        parsed.validate_api_compatibility()?;
        Ok(parsed)
    }

    /// Reads, parses, and checks API compatibility of a manifest file.
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self, RuntimeError> {
        let path = path.as_ref();
        let text = std::fs::read_to_string(path).map_err(|error| RuntimeError::Manifest {
            path: path.to_path_buf(),
            message: format!("read failed: {error}"),
        })?;
        Self::parse_str(&text, Some(path))
    }

    /// Checks that the requested plugin API version is compatible with this host.
    pub fn validate_api_compatibility(&self) -> Result<(), RuntimeError> {
        VersionCheck::api_compatible(&self.api_version)
            .map_err(|message| RuntimeError::abi_mismatch("plugin api_version", "1.0", message))
    }

    /// Returns the manifest entry path when present.
    #[must_use]
    pub fn entry(&self) -> Option<&Path> {
        self.entry.as_deref()
    }
}

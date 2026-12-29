use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::error::RuntimeError;
use crate::types::{ManifestDocument, ManifestSection};

use super::version::VersionCheck;
use super::{ActivationPolicy, PluginIds, PluginKind};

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
        let document: ManifestDocument =
            toml::from_str(text).map_err(|error| RuntimeError::Manifest {
                path: path.clone(),
                message: error.to_string(),
            })?;
        let manifest = Self::from_document(document, source_path)
            .map_err(|message| RuntimeError::Manifest { path, message })?;
        manifest.validate_api_compatibility()?;
        Ok(manifest)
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

    /// Validates manifest field values for programmatically constructed manifests.
    pub(crate) fn validate_fields(&self) -> Result<(), RuntimeError> {
        self.check_fields()
            .map_err(|message| RuntimeError::Manifest {
                path: self
                    .source_path
                    .clone()
                    .unwrap_or_else(|| PathBuf::from("<memory>")),
                message,
            })
    }

    fn check_fields(&self) -> Result<(), String> {
        if !PluginIds::valid(&self.id) {
            return Err(format!("invalid plugin id {:?}", self.id));
        }
        if !VersionCheck::valid_semver(&self.version) {
            return Err(format!("invalid plugin version {:?}", self.version));
        }
        if VersionCheck::parse_core(&self.api_version, 1, 3).is_none() {
            return Err(format!("invalid api_version {:?}", self.api_version));
        }
        if self
            .entry
            .as_ref()
            .is_some_and(|entry| entry.as_os_str().is_empty())
        {
            return Err("entry must not be empty".to_owned());
        }
        for dependency in &self.dependencies {
            if !PluginIds::valid(dependency) {
                return Err(format!("invalid dependency id {dependency:?}"));
            }
        }
        let mut seen = HashSet::new();
        for dependency in &self.dependencies {
            if !seen.insert(dependency.as_str()) {
                return Err(format!("duplicate dependency {dependency:?}"));
            }
        }
        for extension in &self.extensions {
            if extension.is_empty() || extension.starts_with('.') {
                return Err(format!("invalid extension {extension:?}"));
            }
        }
        Ok(())
    }

    fn from_document(
        document: ManifestDocument,
        source_path: Option<&Path>,
    ) -> Result<Self, String> {
        let ManifestDocument { plugin } = document;
        let ManifestSection {
            id,
            version,
            api_version,
            kind,
            entry,
            activation,
            dependencies,
            extensions,
        } = plugin;
        if !PluginIds::valid(&id) {
            return Err(format!("invalid plugin id {id:?}"));
        }
        if !VersionCheck::valid_semver(&version) {
            return Err(format!("invalid plugin version {version:?}"));
        }
        if VersionCheck::parse_core(&api_version, 1, 3).is_none() {
            return Err(format!("invalid api_version {api_version:?}"));
        }
        let kind: PluginKind = kind
            .parse()
            .map_err(|_| format!("invalid plugin kind {kind:?}"))?;
        if entry.is_empty() {
            return Err("entry must not be empty".to_owned());
        }
        let base = source_path
            .and_then(Path::parent)
            .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
        let raw_entry = PathBuf::from(&entry);
        let entry = if raw_entry.is_absolute() {
            raw_entry
        } else {
            base.join(raw_entry)
        };
        let activation_text = activation.unwrap_or_else(|| "explicit".to_owned());
        let activation: ActivationPolicy = activation_text
            .parse()
            .map_err(|_| format!("invalid activation policy {activation_text:?}"))?;
        for dependency in &dependencies {
            if !PluginIds::valid(dependency) {
                return Err(format!("invalid dependency id {dependency:?}"));
            }
        }
        let mut seen = std::collections::HashSet::new();
        for dependency in &dependencies {
            if !seen.insert(dependency.as_str()) {
                return Err(format!("duplicate dependency {dependency:?}"));
            }
        }
        for extension in &extensions {
            if extension.is_empty() || extension.starts_with('.') {
                return Err(format!("invalid extension {extension:?}"));
            }
        }
        let mut manifest = Self::new(id, version, api_version, kind);
        manifest.source_path = source_path.map(Path::to_path_buf);
        manifest.entry = Some(entry);
        manifest.activation = activation;
        manifest.dependencies = dependencies;
        manifest.extensions = extensions;
        Ok(manifest)
    }
}

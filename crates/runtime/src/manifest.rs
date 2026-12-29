//! `plugin.toml` manifest parsing and validation.
//!
//! Only the `[plugin]` table is accepted. Parsing is deliberately dependency
//! free and never loads code.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use abi::PluginAbi;

use crate::error::RuntimeError;

/// Declared plugin role.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PluginKind {
    Language,
    Syntax,
    Mixed,
    General,
}

impl PluginKind {
    /// Parses a manifest `kind` value.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "language" => Some(Self::Language),
            "syntax" => Some(Self::Syntax),
            "mixed" => Some(Self::Mixed),
            "general" => Some(Self::General),
            _ => None,
        }
    }

    /// Returns the canonical manifest spelling.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Language => "language",
            Self::Syntax => "syntax",
            Self::Mixed => "mixed",
            Self::General => "general",
        }
    }
}

/// When the runtime should activate a loaded plugin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivationPolicy {
    /// Activated by [`crate::PluginRuntime::activate_eager`].
    Eager,
    /// Kept inactive until an explicit activation request.
    Lazy,
    /// Kept inactive until an explicit activation request.
    Explicit,
}

impl ActivationPolicy {
    /// Parses a manifest `activation` value.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "eager" => Some(Self::Eager),
            "lazy" => Some(Self::Lazy),
            "explicit" => Some(Self::Explicit),
            _ => None,
        }
    }

    /// Returns the canonical manifest spelling.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Eager => "eager",
            Self::Lazy => "lazy",
            Self::Explicit => "explicit",
        }
    }
}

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

/// Lexed value in the `[plugin]` table.
#[derive(Clone, Debug)]
enum ManifestValue {
    Text(String),
    Array(Vec<String>),
}

impl PluginManifest {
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

    /// Builds a manifest for a statically linked descriptor.
    pub fn for_builtin(
        id: &str,
        version: &str,
        kind: PluginKind,
        activation: ActivationPolicy,
        dependencies: Vec<String>,
        extensions: Vec<String>,
    ) -> Result<Self, RuntimeError> {
        let path = PathBuf::from("<builtin>");
        if !PluginIds::valid(id) {
            return Err(RuntimeError::Manifest {
                path,
                message: format!("invalid plugin id {id:?}"),
            });
        }
        if !VersionCheck::valid_semver(version) {
            return Err(RuntimeError::Manifest {
                path,
                message: format!("invalid plugin version {version:?}"),
            });
        }
        for dependency in &dependencies {
            if !PluginIds::valid(dependency) {
                return Err(RuntimeError::Manifest {
                    path,
                    message: format!("invalid dependency id {dependency:?}"),
                });
            }
        }
        for extension in &extensions {
            if extension.is_empty() || extension.starts_with('.') {
                return Err(RuntimeError::Manifest {
                    path,
                    message: format!("invalid extension {extension:?}"),
                });
            }
        }
        Ok(Self {
            source_path: None,
            id: id.to_owned(),
            version: version.to_owned(),
            api_version: format!("{}.{}", PluginAbi::MAJOR, PluginAbi::MINOR),
            kind,
            entry: None,
            activation,
            dependencies,
            extensions,
        })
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

use version_check::VersionCheck;
mod version_check;
pub(crate) use plugin_ids::PluginIds;
mod plugin_ids;
use manifest_parser::ManifestParser;
mod manifest_parser;

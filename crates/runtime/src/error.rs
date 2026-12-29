//! Structured runtime errors.

use std::fmt;
use std::path::PathBuf;

use wrapper::ManjaStatus;

/// Error returned by document providers and mapped onto the C ABI.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DocumentError {
    /// No document provider is configured.
    Unavailable,
    /// The document identifier is unknown.
    DocumentNotFound,
    /// The document exists, but the requested version does not.
    VersionNotFound,
    /// The requested offset or range is outside the document.
    InvalidRange,
    /// Provider-specific failure.
    Failure(String),
}

impl DocumentError {
    /// Converts a provider error into the matching C ABI status code.
    #[must_use]
    pub fn status(&self) -> i32 {
        match self {
            Self::Unavailable => ManjaStatus::UNSUPPORTED,
            Self::DocumentNotFound | Self::VersionNotFound => ManjaStatus::NOT_FOUND,
            Self::InvalidRange => ManjaStatus::INVALID_ARGUMENT,
            Self::Failure(_) => ManjaStatus::INTERNAL,
        }
    }
}

impl fmt::Display for DocumentError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable => formatter.write_str("document provider unavailable"),
            Self::DocumentNotFound => formatter.write_str("document not found"),
            Self::VersionNotFound => formatter.write_str("document version not found"),
            Self::InvalidRange => formatter.write_str("document range is invalid"),
            Self::Failure(message) => write!(formatter, "document provider failure: {message}"),
        }
    }
}

impl std::error::Error for DocumentError {}

/// Rich error type for host-facing runtime operations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RuntimeError {
    /// Manifest syntax, missing key, or I/O failure.
    Manifest {
        path: PathBuf,
        message: String,
    },
    /// Descriptor field or layout was invalid.
    InvalidDescriptor {
        plugin: Option<String>,
        field: String,
        message: String,
    },
    /// ABI, struct-size, grammar, or API version mismatch.
    AbiMismatch {
        subject: String,
        expected: String,
        found: String,
    },
    /// Manifest metadata does not match the descriptor exported by the plugin.
    ManifestMismatch {
        plugin: String,
        field: String,
        manifest: String,
        descriptor: String,
    },
    /// Dynamic library could not be loaded.
    LibraryLoad {
        path: PathBuf,
        message: String,
    },
    /// Dynamic library does not export the canonical descriptor symbol.
    MissingSymbol {
        path: PathBuf,
        symbol: String,
    },
    /// A plugin with this identifier is already registered.
    DuplicatePlugin {
        id: String,
    },
    /// A language with this identifier is already registered.
    DuplicateLanguage {
        id: String,
    },
    /// A syntax service is already registered.
    DuplicateSyntaxService,
    UnknownPlugin {
        id: String,
    },
    MissingDependency {
        plugin: String,
        dependency: String,
    },
    DependencyCycle {
        chain: Vec<String>,
    },
    ActivationFailed {
        plugin: String,
        status: i32,
    },
    DeactivationFailed {
        plugin: String,
        status: i32,
    },
    InvalidState {
        message: String,
    },
    InvalidArgument {
        message: String,
    },
    Document(DocumentError),
    /// A plugin call returned a non-OK status code.
    PluginStatus {
        plugin: String,
        operation: String,
        status: i32,
    },
    Internal {
        message: String,
    },
}

impl RuntimeError {
    /// Creates an invalid-descriptor error for a named field.
    #[must_use]
    pub fn invalid_descriptor(
        plugin: Option<&str>,
        field: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self::InvalidDescriptor {
            plugin: plugin.map(str::to_owned),
            field: field.into(),
            message: message.into(),
        }
    }

    /// Creates an ABI mismatch error.
    #[must_use]
    pub fn abi_mismatch(
        subject: impl Into<String>,
        expected: impl Into<String>,
        found: impl Into<String>,
    ) -> Self {
        Self::AbiMismatch {
            subject: subject.into(),
            expected: expected.into(),
            found: found.into(),
        }
    }

    /// Returns the closest C ABI status code for this error.
    #[must_use]
    pub fn status(&self) -> i32 {
        match self {
            Self::Manifest { .. }
            | Self::InvalidDescriptor { .. }
            | Self::InvalidArgument { .. } => ManjaStatus::INVALID_ARGUMENT,
            Self::AbiMismatch { .. }
            | Self::ManifestMismatch { .. }
            | Self::MissingSymbol { .. } => ManjaStatus::ABI_MISMATCH,
            Self::DuplicatePlugin { .. }
            | Self::DuplicateLanguage { .. }
            | Self::DuplicateSyntaxService => ManjaStatus::ALREADY_EXISTS,
            Self::UnknownPlugin { .. } | Self::MissingDependency { .. } => ManjaStatus::NOT_FOUND,
            Self::DependencyCycle { .. } | Self::InvalidState { .. } => ManjaStatus::INVALID_STATE,
            Self::ActivationFailed { status, .. }
            | Self::DeactivationFailed { status, .. }
            | Self::PluginStatus { status, .. } => *status,
            Self::Document(error) => error.status(),
            Self::LibraryLoad { .. } | Self::Internal { .. } => ManjaStatus::INTERNAL,
        }
    }
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Manifest { path, message } => {
                write!(formatter, "manifest {}: {message}", path.display())
            }
            Self::InvalidDescriptor {
                plugin,
                field,
                message,
            } => match plugin {
                Some(plugin) => write!(
                    formatter,
                    "invalid descriptor for plugin {plugin}, field {field}: {message}"
                ),
                None => write!(formatter, "invalid descriptor, field {field}: {message}"),
            },
            Self::AbiMismatch {
                subject,
                expected,
                found,
            } => write!(
                formatter,
                "ABI mismatch for {subject}: expected {expected}, found {found}"
            ),
            Self::ManifestMismatch {
                plugin,
                field,
                manifest,
                descriptor,
            } => write!(
                formatter,
                "manifest mismatch for plugin {plugin}, field {field}: manifest has {manifest}, descriptor has {descriptor}"
            ),
            Self::LibraryLoad { path, message } => {
                write!(formatter, "failed to load {}: {message}", path.display())
            }
            Self::MissingSymbol { path, symbol } => write!(
                formatter,
                "{} does not export required symbol {symbol}",
                path.display()
            ),
            Self::DuplicatePlugin { id } => write!(formatter, "duplicate plugin ID {id}"),
            Self::DuplicateLanguage { id } => write!(formatter, "duplicate language ID {id}"),
            Self::DuplicateSyntaxService => {
                formatter.write_str("syntax service already registered")
            }
            Self::UnknownPlugin { id } => write!(formatter, "plugin not registered: {id}"),
            Self::MissingDependency { plugin, dependency } => {
                write!(
                    formatter,
                    "plugin {plugin} depends on missing plugin {dependency}"
                )
            }
            Self::DependencyCycle { chain } => {
                write!(formatter, "plugin dependency cycle: {}", chain.join(" -> "))
            }
            Self::ActivationFailed { plugin, status } => {
                write!(
                    formatter,
                    "plugin {plugin} activation failed with status {status}"
                )
            }
            Self::DeactivationFailed { plugin, status } => {
                write!(
                    formatter,
                    "plugin {plugin} deactivation failed with status {status}"
                )
            }
            Self::InvalidState { message } => write!(formatter, "invalid state: {message}"),
            Self::InvalidArgument { message } => write!(formatter, "invalid argument: {message}"),
            Self::Document(error) => write!(formatter, "{error}"),
            Self::PluginStatus {
                plugin,
                operation,
                status,
            } => write!(
                formatter,
                "plugin {plugin} operation {operation} failed with status {status}"
            ),
            Self::Internal { message } => write!(formatter, "internal error: {message}"),
        }
    }
}

impl std::error::Error for RuntimeError {}

impl From<DocumentError> for RuntimeError {
    fn from(value: DocumentError) -> Self {
        Self::Document(value)
    }
}

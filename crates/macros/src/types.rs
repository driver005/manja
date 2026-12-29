//! Plain attribute and rule models shared by the derive implementations.

use syn::{Expr, Ident, LitStr, Path, Type};

/// Container-level configuration for `#[derive(Validate)]`.
pub(crate) struct ValidateConfig {
    /// Error constructor path.
    pub(crate) error: Option<Path>,
    /// Default ABI status expression; presence selects ABI error mode.
    pub(crate) status: Option<Expr>,
    /// Success error type used in `Result<(), ErrorType>`.
    pub(crate) error_type: Option<Type>,
}

impl ValidateConfig {
    /// Creates an empty validate configuration.
    pub(crate) fn new() -> Self {
        Self {
            error: None,
            status: None,
            error_type: None,
        }
    }

    /// Consumes the configuration; it owns only parsed syntax.
    #[allow(dead_code)]
    pub(crate) fn destroy(self) {}
}

/// Supported validation rule kinds.
#[derive(Clone, Copy)]
pub(crate) enum RuleKind {
    /// ASCII identifier characters.
    Identifier,
    /// Optional ASCII identifier characters.
    OptionalIdentifier,
    /// Non-empty string.
    NonEmpty,
    /// Optional non-empty string.
    OptionalNonEmpty,
    /// String matches one allowed literal.
    OneOf,
    /// Validate every element through its own `validate` method.
    Each,
    /// Plugin identifier rule.
    PluginId,
    /// Semver rule.
    Semver,
    /// File extension rule.
    Extensions,
    /// Non-empty string collection entries.
    NonEmptyItems,
    /// Non-empty delimiter pairs.
    NonEmptyPairs,
    /// Inclusive numeric range.
    Range,
}

/// One parsed field validation rule.
pub(crate) struct ValidateRule {
    /// Target field identifier.
    pub(crate) field: Ident,
    /// Whether the target field is syntactically an `Option`.
    pub(crate) is_option: bool,
    /// Rule kind.
    pub(crate) kind: RuleKind,
    /// Optional ABI field label for errors.
    pub(crate) error_field: Option<String>,
    /// Optional fixed error message literal.
    pub(crate) message: Option<LitStr>,
    /// Optional plugin-context expression for ABI errors.
    pub(crate) plugin: Option<Expr>,
    /// Optional per-rule ABI status expression.
    pub(crate) status: Option<Expr>,
    /// Inclusive lower bound for `range`.
    pub(crate) min: Option<i64>,
    /// Inclusive upper bound for `range`.
    pub(crate) max: Option<i64>,
    /// Allowed string literals for `one_of`.
    pub(crate) one_of: Vec<LitStr>,
}

impl ValidateRule {
    /// Creates a validation rule for `field` with its parsed kind.
    pub(crate) fn new(field: Ident, is_option: bool, kind: RuleKind) -> Self {
        Self {
            field,
            is_option,
            kind,
            error_field: None,
            message: None,
            plugin: None,
            status: None,
            min: None,
            max: None,
            one_of: Vec::new(),
        }
    }

    /// Consumes the rule; it owns only parsed syntax.
    #[allow(dead_code)]
    pub(crate) fn destroy(self) {}
}

/// Container-level configuration for `#[derive(Require)]`.
pub(crate) struct RequireConfig {
    /// Error constructor path.
    pub(crate) error: Option<Path>,
    /// ABI status expression.
    pub(crate) status: Option<Expr>,
    /// Success error type used in `Result<(), ErrorType>`.
    pub(crate) error_type: Option<Type>,
}

impl RequireConfig {
    /// Creates an empty require configuration.
    pub(crate) fn new() -> Self {
        Self {
            error: None,
            status: None,
            error_type: None,
        }
    }

    /// Consumes the configuration; it owns only parsed syntax.
    #[allow(dead_code)]
    pub(crate) fn destroy(self) {}
}

/// Supported required-callback rule kinds.
#[derive(Clone, Copy)]
pub(crate) enum RequireKind {
    /// Optional callback must be present.
    Callback,
    /// Optional grammar callback must be present and return a non-null pointer.
    Grammar,
}

/// One parsed required-callback rule.
pub(crate) struct RequireRule {
    /// Rule kind.
    pub(crate) kind: RequireKind,
    /// Field access expression resolved relative to `self`.
    pub(crate) path: Expr,
    /// Error field label.
    pub(crate) label: String,
    /// Optional fixed error message literal for absent callbacks.
    pub(crate) message: Option<LitStr>,
    /// Optional plugin-context expression for ABI errors.
    pub(crate) plugin: Option<Expr>,
}

impl RequireRule {
    /// Creates a required-callback rule.
    pub(crate) fn new(kind: RequireKind, path: Expr, label: String) -> Self {
        Self {
            kind,
            path,
            label,
            message: None,
            plugin: None,
        }
    }

    /// Consumes the rule; it owns only parsed syntax.
    #[allow(dead_code)]
    pub(crate) fn destroy(self) {}
}

//! One named scalar type alias.

use serde::Deserialize;

/// One named scalar type alias.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypeAliasDef {
    /// Alias name in both C and Rust.
    pub name: String,
    /// Underlying type.
    #[serde(rename = "type")]
    pub abi_type: String,
    /// Documentation comment.
    pub doc: String,
}

impl TypeAliasDef {
    /// Creates a type alias with its name, underlying ABI type spelling, and documentation.
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        abi_type: impl Into<String>,
        doc: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            abi_type: abi_type.into(),
            doc: doc.into(),
        }
    }

    /// Consumes the definition; it is a pure value with no external resources.
    pub fn destroy(self) {}
}

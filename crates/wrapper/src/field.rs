//! One struct field.

use serde::Deserialize;

/// One struct field.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldDef {
    /// Field name.
    pub name: String,
    /// Field type.
    #[serde(rename = "type")]
    pub abi_type: String,
    /// Optional field documentation.
    #[serde(default)]
    pub doc: String,
}

impl FieldDef {
    /// Creates a field definition with its name, ABI type spelling, and documentation.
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

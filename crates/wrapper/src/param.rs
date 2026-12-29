//! One callback parameter.

use serde::Deserialize;

/// One callback parameter.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParamDef {
    /// Parameter name.
    pub name: String,
    /// ABI-safe type.
    #[serde(rename = "type")]
    pub abi_type: String,
    /// Marks the raw handler context pointer excluded from trait methods.
    #[serde(default)]
    pub context: bool,
}

impl ParamDef {
    /// Creates a non-context parameter with its name and ABI type spelling.
    #[must_use]
    pub fn new(name: impl Into<String>, abi_type: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            abi_type: abi_type.into(),
            context: false,
        }
    }

    /// Consumes the definition; it is a pure value with no external resources.
    pub fn destroy(self) {}
}

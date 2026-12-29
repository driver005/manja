//! One ABI-wide constant.

use serde::Deserialize;

use crate::types::ConstantValue;

/// One ABI-wide constant.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Constant {
    /// Rust associated constant group (`PluginAbi`).
    pub group: String,
    /// Rust constant name.
    pub name: String,
    /// C macro name when emitted in the header.
    #[serde(default)]
    pub c_name: Option<String>,
    /// Constant kind: `int`, `bytes`, or `header_text`.
    pub kind: String,
    /// Rust scalar type for integer constants.
    #[serde(default)]
    pub rust_type: Option<String>,
    /// Integer or string value.
    #[serde(default)]
    pub value: Option<ConstantValue>,
    /// C integer suffix such as `u`.
    #[serde(default)]
    pub c_suffix: Option<String>,
    /// Documentation comment.
    pub doc: String,
}

impl Constant {
    /// Creates a constant with its group, name, kind, and documentation; optional C and Rust
    /// emission details start unset.
    #[must_use]
    pub fn new(
        group: impl Into<String>,
        name: impl Into<String>,
        kind: impl Into<String>,
        doc: impl Into<String>,
    ) -> Self {
        Self {
            group: group.into(),
            name: name.into(),
            c_name: None,
            kind: kind.into(),
            rust_type: None,
            value: None,
            c_suffix: None,
            doc: doc.into(),
        }
    }

    /// Consumes the constant; it is a pure value with no external resources.
    pub fn destroy(self) {}
}

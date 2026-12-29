//! One function-pointer callback typedef.

use serde::Deserialize;

use crate::param::ParamDef;

/// One function-pointer callback typedef.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CallbackDef {
    /// Typedef/alias name in both C and Rust.
    pub name: String,
    /// Documentation comment.
    pub doc: String,
    /// Return type, or `void`.
    pub returns: String,
    /// Parameter list in order.
    #[serde(default)]
    pub params: Vec<ParamDef>,
}

impl CallbackDef {
    /// Creates a callback definition with its typedef name, documentation, return type, and
    /// parameter list.
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        doc: impl Into<String>,
        returns: impl Into<String>,
        params: Vec<ParamDef>,
    ) -> Self {
        Self {
            name: name.into(),
            doc: doc.into(),
            returns: returns.into(),
            params,
        }
    }

    /// Consumes the definition; it is a pure value with no external resources.
    pub fn destroy(self) {}
}

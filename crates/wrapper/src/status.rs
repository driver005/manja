//! One status code.

use serde::Deserialize;

/// One status code.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatusCode {
    /// Rust `ManjaStatus` constant name.
    pub name: String,
    /// C macro name.
    pub c_name: String,
    /// Numeric status code.
    pub value: i32,
    /// Documentation comment.
    pub doc: String,
}

impl StatusCode {
    /// Creates a status code with its Rust name, C macro name, numeric value, and documentation.
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        c_name: impl Into<String>,
        value: i32,
        doc: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            c_name: c_name.into(),
            value,
            doc: doc.into(),
        }
    }

    /// Consumes the status code; it is a pure value with no external resources.
    pub fn destroy(self) {}
}

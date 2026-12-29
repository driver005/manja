//! Mapping of a callback field to a handler trait method.

use serde::Deserialize;

/// Mapping of one callback field to a handler trait method.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InterfaceCallback {
    /// Struct callback field name.
    pub field: String,
    /// Callback typedef name.
    pub callback: String,
    /// Trait method name.
    pub method: String,
    /// Panic policy: `error` (i32 returns INTERNAL) or `ignore` (void).
    pub panic: String,
    /// Documentation comment for the trait method.
    pub doc: String,
}

impl InterfaceCallback {
    /// Creates a callback mapping with its field, callback typedef, method, panic policy, and
    /// documentation.
    #[must_use]
    pub fn new(
        field: impl Into<String>,
        callback: impl Into<String>,
        method: impl Into<String>,
        panic: impl Into<String>,
        doc: impl Into<String>,
    ) -> Self {
        Self {
            field: field.into(),
            callback: callback.into(),
            method: method.into(),
            panic: panic.into(),
            doc: doc.into(),
        }
    }

    /// Consumes the mapping; it is a pure value with no external resources.
    pub fn destroy(self) {}
}

use super::*;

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

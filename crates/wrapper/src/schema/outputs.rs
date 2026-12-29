use super::*;

/// Output paths relative to the workspace root.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Outputs {
    /// C header path.
    pub header: String,
    /// Generated Rust contract crate root.
    pub rust_lib: String,
    /// Generated Rust glue module.
    pub rust_glue: String,
    /// Generated Rust tests module.
    pub rust_tests: String,
}

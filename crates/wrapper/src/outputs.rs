//! Output path configuration for generated files.

use serde::Deserialize;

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

impl Outputs {
    /// Derived path for generated Rust type declarations.
    #[must_use]
    pub fn rust_types(&self) -> String {
        Self::sibling_path(&self.rust_lib, "types.rs")
    }

    /// Derived path for generated Rust constants.
    #[must_use]
    pub fn rust_consts(&self) -> String {
        Self::sibling_path(&self.rust_lib, "consts.rs")
    }

    fn sibling_path(output_file: &str, file_name: &str) -> String {
        let path = std::path::Path::new(output_file);
        let directory = path.parent().map_or_else(
            || std::path::PathBuf::from(""),
            |parent| parent.to_path_buf(),
        );
        directory
            .join(file_name)
            .to_string_lossy()
            .replace('\\', "/")
    }
}

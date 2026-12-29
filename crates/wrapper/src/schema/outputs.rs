//! Output path configuration for generated files.

use std::collections::HashSet;
use std::path::Path;

use serde::Deserialize;

use crate::error::GeneratorError;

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
    /// Creates output path configuration from the four generated paths.
    #[must_use]
    pub fn new(
        header: impl Into<String>,
        rust_lib: impl Into<String>,
        rust_glue: impl Into<String>,
        rust_tests: impl Into<String>,
    ) -> Self {
        Self {
            header: header.into(),
            rust_lib: rust_lib.into(),
            rust_glue: rust_glue.into(),
            rust_tests: rust_tests.into(),
        }
    }

    /// Consumes the configuration; it is a pure value with no external resources.
    pub fn destroy(self) {}

    /// Validates relative output path shape and uniqueness.
    pub(crate) fn validate(&self) -> Result<(), GeneratorError> {
        let outputs = [
            ("header", &self.header),
            ("rust_lib", &self.rust_lib),
            ("rust_glue", &self.rust_glue),
            ("rust_tests", &self.rust_tests),
        ];
        let mut seen = HashSet::new();
        for (label, path) in outputs {
            if path.is_empty()
                || Path::new(path).is_absolute()
                || Path::new(path)
                    .components()
                    .any(|component| matches!(component, std::path::Component::ParentDir))
            {
                return Err(GeneratorError::schema(format!(
                    "invalid relative output path for {label}: `{path}`"
                )));
            }
            if !seen.insert(path.as_str()) {
                return Err(GeneratorError::schema(format!(
                    "duplicate output path for {label}: `{path}`"
                )));
            }
        }
        Ok(())
    }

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

    /// Derived path for generated Rust descriptor conversion code.
    #[must_use]
    pub fn rust_convert(&self) -> String {
        Self::sibling_path(&self.rust_lib, "convert.rs")
    }

    /// Derived path for generated generic service handle code.
    #[must_use]
    pub fn rust_service(&self) -> String {
        Self::sibling_path(&self.rust_lib, "service.rs")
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

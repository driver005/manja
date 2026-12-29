//! Deterministic generation and output checking.

use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::emit::c::HeaderEmitter;
use crate::emit::glue::GlueEmitter;
use crate::emit::rust::RustEmitter;
use crate::emit::tests::TestsEmitter;
use crate::error::GeneratorError;
use crate::schema::Schema;

/// Workspace generator bound to one root directory and its schema.
pub struct Generator {
    root: PathBuf,
    schema: Schema,
}

impl Generator {
    /// Opens `<root>/abi/plugin.v1.toml`.
    pub fn open(root: impl Into<PathBuf>) -> Result<Self, GeneratorError> {
        let root = root.into();
        let schema_path = root.join(Schema::relative_schema_path());
        let schema = Schema::load(&schema_path)?;
        Ok(Self { root, schema })
    }

    /// Creates a generator from an already validated schema.
    #[must_use]
    pub fn new(root: impl Into<PathBuf>, schema: Schema) -> Self {
        Self {
            root: root.into(),
            schema,
        }
    }

    /// Workspace root directory.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Parsed schema.
    #[must_use]
    pub fn schema(&self) -> &Schema {
        &self.schema
    }

    /// Renders every generated file keyed by output path relative to root.
    pub fn render(&self) -> Result<BTreeMap<String, String>, GeneratorError> {
        let include_path = self.include_path()?;
        let mut files = BTreeMap::new();
        files.insert(
            self.schema.outputs.header.clone(),
            HeaderEmitter::new(&self.schema).render()?,
        );
        files.insert(
            self.schema.outputs.rust_lib.clone(),
            self.format_rust(RustEmitter::new(&self.schema, &include_path).render()?)?,
        );
        files.insert(
            self.schema.outputs.rust_glue.clone(),
            self.format_rust(GlueEmitter::new(&self.schema).render()?)?,
        );
        files.insert(
            self.schema.outputs.rust_tests.clone(),
            self.format_rust(TestsEmitter::new(&self.schema).render()?)?,
        );
        Ok(files)
    }

    fn format_rust(&self, content: String) -> Result<String, GeneratorError> {
        let mut command = Command::new("rustfmt");
        command
            .arg("--edition")
            .arg("2024")
            .arg("--emit")
            .arg("stdout");
        let config = self.root.join("rustfmt.toml");
        if config.is_file() {
            command.arg("--config-path").arg(config);
        }
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command
            .spawn()
            .map_err(|error| GeneratorError::io("rustfmt", &error))?;
        {
            let mut stdin = child
                .stdin
                .take()
                .ok_or_else(|| GeneratorError::output("rustfmt stdin unavailable"))?;
            stdin
                .write_all(content.as_bytes())
                .map_err(|error| GeneratorError::io("rustfmt stdin", &error))?;
        }
        let output = child
            .wait_with_output()
            .map_err(|error| GeneratorError::io("rustfmt", &error))?;
        if !output.status.success() {
            return Err(GeneratorError::output(format!(
                "rustfmt failed: {}",
                String::from_utf8_lossy(&output.stderr)
            )));
        }
        String::from_utf8(output.stdout)
            .map_err(|_| GeneratorError::output("rustfmt emitted non-UTF-8 output"))
    }

    /// Writes every generated file to the workspace.
    pub fn generate(&self) -> Result<(), GeneratorError> {
        for (relative, content) in self.render()? {
            let path = self.root.join(&relative);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|error| GeneratorError::io(parent, &error))?;
            }
            std::fs::write(&path, content).map_err(|error| GeneratorError::io(&path, &error))?;
        }
        Ok(())
    }

    /// Verifies checked-in outputs match fresh generation.
    pub fn check(&self) -> Result<(), GeneratorError> {
        let mut problems = Vec::new();
        for (relative, expected) in self.render()? {
            let path = self.root.join(&relative);
            match std::fs::read_to_string(&path) {
                Ok(actual) if actual == expected => {}
                Ok(_) => problems.push(format!("{relative} is out of date")),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    problems.push(format!("{relative} is missing"));
                }
                Err(error) => problems.push(format!("{relative}: {error}")),
            }
        }
        if problems.is_empty() {
            Ok(())
        } else {
            Err(GeneratorError::output(format!(
                "generated outputs are out of date; run `cargo run -p wrapper -- generate`:\n  - {}",
                problems.join("\n  - ")
            )))
        }
    }

    /// Computes the `include_str!` path from the generated Rust lib to header.
    fn include_path(&self) -> Result<String, GeneratorError> {
        let lib = Path::new(&self.schema.outputs.rust_lib);
        let header = Path::new(&self.schema.outputs.header);
        let from: Vec<String> = lib
            .parent()
            .unwrap_or_else(|| Path::new(""))
            .components()
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .collect();
        let target: Vec<String> = header
            .components()
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .collect();
        let mut common = 0;
        while common < from.len() && common < target.len() && from[common] == target[common] {
            common += 1;
        }
        let mut result = String::new();
        for _ in common..from.len() {
            result.push_str("../");
        }
        for (index, part) in target.iter().enumerate().skip(common) {
            if index > common {
                result.push('/');
            }
            result.push_str(part);
        }
        if result.is_empty() {
            return Err(GeneratorError::output(
                "could not compute include path from rust_lib to header",
            ));
        }
        Ok(result)
    }
}

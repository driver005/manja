//! Deterministic generation and output checking.

use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::emit::contract::ContractEmitter;
use crate::emit::convert::ConvertEmitter;
use crate::emit::glue::GlueEmitter;
use crate::emit::header::HeaderEmitter;
use crate::emit::rust::RustEmitter;
use crate::emit::service::ServiceEmitter;
use crate::error::GeneratorError;
use crate::schema::Schema;
use crate::support::RustSupport;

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

    /// Consumes the generator; its paths and schema drop with it.
    pub fn destroy(self) {}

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
        for (path, content) in RustEmitter::new(&self.schema, &include_path).render()? {
            files.insert(path, self.format_rust(content)?);
        }
        for (path, content) in ConvertEmitter::new(&self.schema).render()? {
            files.insert(path, self.format_rust(content)?);
        }
        for (path, content) in GlueEmitter::new(&self.schema).render()? {
            files.insert(path, self.format_rust(content)?);
        }
        for (path, content) in ServiceEmitter::new(&self.schema).render()? {
            files.insert(path, self.format_rust(content)?);
        }
        for (path, content) in ContractEmitter::new(&self.schema).render()? {
            files.insert(path, self.format_rust(content)?);
        }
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

    /// Writes every generated file to the workspace and removes stale generated files.
    pub fn generate(&self) -> Result<(), GeneratorError> {
        let rendered = self.render()?;
        for (relative, content) in &rendered {
            let path = self.root.join(relative);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|error| GeneratorError::io(parent, &error))?;
            }
            std::fs::write(&path, content).map_err(|error| GeneratorError::io(&path, &error))?;
        }
        let stale = self.stale_generated_files(&rendered)?;
        for relative in &stale {
            let path = self.root.join(relative);
            std::fs::remove_file(&path).map_err(|error| GeneratorError::io(&path, &error))?;
            let mut parent = path.parent();
            while let Some(directory) = parent {
                if directory == self.root || !directory.starts_with(&self.root) {
                    break;
                }
                if std::fs::remove_dir(directory).is_err() {
                    break;
                }
                parent = directory.parent();
            }
        }
        Ok(())
    }

    /// Verifies checked-in outputs match fresh generation and no stale generated files remain.
    pub fn check(&self) -> Result<(), GeneratorError> {
        let rendered = self.render()?;
        let mut problems = Vec::new();
        for (relative, expected) in &rendered {
            let path = self.root.join(relative);
            match std::fs::read_to_string(&path) {
                Ok(actual) if actual == *expected => {}
                Ok(_) => problems.push(format!("{relative} is out of date")),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    problems.push(format!("{relative} is missing"));
                }
                Err(error) => problems.push(format!("{relative}: {error}")),
            }
        }
        for relative in self.stale_generated_files(&rendered)? {
            problems.push(format!(
                "{relative} is a stale generated file (out of date)"
            ));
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

    fn stale_generated_files(
        &self,
        rendered: &BTreeMap<String, String>,
    ) -> Result<Vec<String>, GeneratorError> {
        let mut roots = self.stale_roots();
        roots.sort();
        roots.dedup();
        let mut files = Vec::new();
        for root in roots {
            if root.is_dir() {
                self.collect_rust_files(&root, &mut files)?;
            }
        }
        let mut stale = Vec::new();
        for path in files {
            let relative = path.strip_prefix(&self.root).map_err(|_| {
                GeneratorError::output(format!(
                    "generated file {} is outside workspace root",
                    path.display()
                ))
            })?;
            let relative = relative.to_string_lossy().replace('\\', "/");
            if rendered.contains_key(&relative) {
                continue;
            }
            let contents =
                std::fs::read(&path).map_err(|error| GeneratorError::io(&path, &error))?;
            if contents.starts_with(RustSupport::GENERATED_PREFIX.as_bytes()) {
                stale.push(relative);
            }
        }
        stale.sort();
        Ok(stale)
    }

    fn stale_roots(&self) -> Vec<PathBuf> {
        vec![
            self.output_dir(&self.schema.outputs.rust_lib),
            self.output_dir(&self.schema.outputs.rust_service()),
            self.output_dir(&self.schema.outputs.rust_tests),
        ]
    }

    fn output_dir(&self, output: &str) -> PathBuf {
        let path = Path::new(output);
        let directory = path.parent().unwrap_or_else(|| Path::new(""));
        self.root.join(directory)
    }

    fn collect_rust_files(
        &self,
        directory: &Path,
        files: &mut Vec<PathBuf>,
    ) -> Result<(), GeneratorError> {
        let entries =
            std::fs::read_dir(directory).map_err(|error| GeneratorError::io(directory, &error))?;
        for entry in entries {
            let entry = entry.map_err(|error| GeneratorError::io(directory, &error))?;
            let path = entry.path();
            let file_type = entry
                .file_type()
                .map_err(|error| GeneratorError::io(&path, &error))?;
            if file_type.is_dir() {
                self.collect_rust_files(&path, files)?;
            } else if file_type.is_file()
                && path.extension().and_then(|ext| ext.to_str()) == Some("rs")
            {
                files.push(path);
            }
        }
        Ok(())
    }

    /// Computes the `include_str!` path from the generated Rust constants file to the header.
    fn include_path(&self) -> Result<String, GeneratorError> {
        let consts = self.schema.outputs.rust_consts();
        let source = Path::new(&consts);
        let header = Path::new(&self.schema.outputs.header);
        let from: Vec<String> = source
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
                "could not compute include path from rust_consts to header",
            ));
        }
        Ok(result)
    }
}

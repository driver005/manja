//! Command-line interface for the ABI generator.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::Parser;

use crate::error::GeneratorError;
use crate::generator::Generator;
use crate::types::Command;

/// Parsed command-line invocation.
#[derive(Debug, Parser)]
#[command(
    name = "wrapper",
    version,
    about = "Manja plugin ABI schema generator",
    subcommand_required = true
)]
pub struct Cli {
    #[command(subcommand)]
    command: Command,
    #[arg(long, global = true, value_name = "path")]
    root: Option<PathBuf>,
}

impl Cli {
    /// Creates a CLI invocation for `command` under an optional workspace `root`.
    #[must_use]
    pub(crate) const fn new(command: Command, root: Option<PathBuf>) -> Self {
        Self { command, root }
    }

    /// Consumes the parsed invocation; it is a pure value with no external resources.
    pub fn destroy(self) {}

    /// Parses arguments and executes the requested command.
    pub fn run(args: impl IntoIterator<Item = String>) -> Result<(), GeneratorError> {
        let argv = std::iter::once("wrapper".to_owned()).chain(args);
        let parsed = match <Self as Parser>::try_parse_from(argv) {
            Ok(cli) => cli,
            Err(error)
                if matches!(
                    error.kind(),
                    clap::error::ErrorKind::DisplayHelp | clap::error::ErrorKind::DisplayVersion
                ) =>
            {
                print!("{}", error.render());
                return Ok(());
            }
            Err(error) => {
                return Err(GeneratorError::output(
                    error.render().to_string().trim_end().to_owned(),
                ));
            }
        };
        let command = parsed.command;
        let cli = Self::new(command, parsed.root);
        let root = cli.resolve_root()?;
        cli.destroy();
        match command {
            Command::Generate => {
                let generator = Generator::open(root)?;
                generator.generate()
            }
            Command::Check => {
                let generator = Generator::open(root)?;
                generator.check()
            }
        }
    }

    /// Runs the CLI and maps errors to a process exit code.
    pub fn exit_code(args: impl IntoIterator<Item = String>) -> ExitCode {
        match Self::run(args) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{error}");
                ExitCode::FAILURE
            }
        }
    }

    fn resolve_root(&self) -> Result<PathBuf, GeneratorError> {
        if let Some(root) = &self.root {
            return Ok(root.clone());
        }
        let current = std::env::current_dir().map_err(|error| GeneratorError::io(".", &error))?;
        let mut candidate = current.as_path();
        loop {
            if candidate
                .join(crate::Schema::relative_schema_path())
                .is_file()
            {
                return Ok(candidate.to_path_buf());
            }
            let Some(parent) = candidate.parent() else {
                break;
            };
            if parent == candidate {
                break;
            }
            candidate = parent;
        }
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut candidate = manifest_dir;
        loop {
            if candidate
                .join(crate::Schema::relative_schema_path())
                .is_file()
            {
                return Ok(candidate.to_path_buf());
            }
            let Some(parent) = candidate.parent() else {
                break;
            };
            if parent == candidate {
                break;
            }
            candidate = parent;
        }
        Err(GeneratorError::output(
            "could not find abi/plugin.v1.toml; run from the workspace or pass --root",
        ))
    }
}

//! Command-line interface for the ABI generator.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::error::GeneratorError;
use crate::generator::Generator;

/// Parsed command-line invocation.
pub struct Cli {
    command: Command,
    root: Option<PathBuf>,
}

enum Command {
    Generate,
    Check,
    Help,
}

impl Cli {
    /// Parses arguments and executes the requested command.
    pub fn run(args: impl IntoIterator<Item = String>) -> Result<(), GeneratorError> {
        let cli = Self::parse(args)?;
        match cli.command {
            Command::Generate => {
                let generator = Generator::open(cli.resolve_root()?)?;
                generator.generate()
            }
            Command::Check => {
                let generator = Generator::open(cli.resolve_root()?)?;
                generator.check()
            }
            Command::Help => {
                Self::print_usage();
                Ok(())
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

    fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, GeneratorError> {
        let mut command = None;
        let mut root = None;
        let mut iter = args.into_iter();
        while let Some(arg) = iter.next() {
            match arg.as_str() {
                "--root" => {
                    let value = iter.next().ok_or_else(|| {
                        GeneratorError::output("`--root` requires a directory argument")
                    })?;
                    root = Some(PathBuf::from(value));
                }
                "-h" | "--help" | "help" => {
                    command = Some(Command::Help);
                }
                "generate" => {
                    if command.is_some() {
                        return Err(GeneratorError::output(
                            "multiple commands supplied; expected `generate` or `check`",
                        ));
                    }
                    command = Some(Command::Generate);
                }
                "check" => {
                    if command.is_some() {
                        return Err(GeneratorError::output(
                            "multiple commands supplied; expected `generate` or `check`",
                        ));
                    }
                    command = Some(Command::Check);
                }
                other => {
                    return Err(GeneratorError::output(format!(
                        "unknown argument `{other}`; expected `generate` or `check`"
                    )));
                }
            }
        }
        let command = command.ok_or_else(|| {
            GeneratorError::output("missing command; expected `generate` or `check`")
        })?;
        Ok(Self { command, root })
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

    fn print_usage() {
        println!(
            "Usage: wrapper <generate|check> [--root <workspace>]\n\n\
             Commands:\n  \
               generate  Render header and abi crate files from abi/plugin.v1.toml\n  \
               check     Verify checked-in generated files match the schema\n\n\
             Options:\n  \
               --root <path>  Workspace root (defaults to nearest ancestor with abi/plugin.v1.toml)"
        );
    }
}

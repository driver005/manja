//! Command-line option parsing for the Manja desktop app.

use std::ffi::OsString;
use std::path::PathBuf;

use clap::Parser;

use crate::error::OptionsError;

#[cfg(test)]
#[path = "../tests/options.rs"]
mod tests;

/// Parsed startup options.
#[derive(Clone, Debug, Eq, PartialEq, Parser)]
#[command(name = "manja", version, about = "Manja native modal text editor")]
pub(crate) struct Options {
    /// Directory containing dynamic plugin subdirectories.
    #[arg(long = "plugins", value_name = "DIR")]
    pub(crate) plugin_dir: PathBuf,
    /// Optional file to open at startup.
    #[arg(value_name = "FILE")]
    pub(crate) file: Option<PathBuf>,
}

impl Options {
    /// Creates startup options from a plugin directory and optional file.
    #[allow(dead_code)]
    pub(crate) fn new(plugin_dir: PathBuf, file: Option<PathBuf>) -> Self {
        Self { plugin_dir, file }
    }

    /// Drops this value-only startup configuration.
    #[allow(dead_code)]
    pub(crate) fn destroy(self) {
        let _ = self;
    }

    /// Parses command-line arguments after the program name.
    pub(crate) fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Self, OptionsError> {
        let argv = std::iter::once(OsString::from("manja")).chain(args);
        let options = <Self as Parser>::try_parse_from(argv).map_err(OptionsError::from_clap)?;
        if options.plugin_dir.as_os_str().is_empty() {
            return Err(OptionsError::new("--plugins requires a directory path"));
        }
        Ok(options)
    }
}

//! Command-line option parsing for the Manja desktop app.

use std::ffi::OsString;
use std::path::PathBuf;

use crate::error::OptionsError;

/// Parsed startup options.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Options {
    /// Directory containing dynamic plugin subdirectories.
    pub(crate) plugin_dir: PathBuf,
    /// Optional file to open at startup.
    pub(crate) file: Option<PathBuf>,
}

impl Options {
    /// Parses command-line arguments after the program name.
    pub(crate) fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Self, OptionsError> {
        let mut args = args.into_iter();
        let mut plugin_dir: Option<PathBuf> = None;
        let mut file: Option<PathBuf> = None;

        while let Some(argument) = args.next() {
            if argument == "--plugins" {
                if plugin_dir.is_some() {
                    return Err(OptionsError::new("--plugins may only be specified once"));
                }
                let Some(value) = args.next() else {
                    return Err(OptionsError::new("--plugins requires a directory path"));
                };
                if value.is_empty() || value.to_string_lossy().starts_with("--") {
                    return Err(OptionsError::new("--plugins requires a directory path"));
                }
                plugin_dir = Some(PathBuf::from(value));
            } else if argument.to_string_lossy().starts_with('-') && argument != "-" {
                return Err(OptionsError::new(format!(
                    "unknown option {}",
                    argument.to_string_lossy()
                )));
            } else if file.is_some() {
                return Err(OptionsError::new(format!(
                    "unexpected extra argument {}",
                    argument.to_string_lossy()
                )));
            } else {
                file = Some(PathBuf::from(argument));
            }
        }

        let Some(plugin_dir) = plugin_dir else {
            return Err(OptionsError::new("missing required --plugins <dir> option"));
        };
        Ok(Self { plugin_dir, file })
    }
}

#[cfg(test)]
#[path = "../tests/options.rs"]
mod tests;

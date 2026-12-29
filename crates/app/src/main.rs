//! Manja desktop application entry point.

mod app;
mod clipboard;
mod commands;
mod consts;
mod document;
mod documentplugin;
mod editorview;
mod error;
mod find;
mod highlight;
mod keymap;
mod language;
mod options;
mod prompt;
mod shell;
mod smoke;
mod syntax;
mod types;
mod view;

#[cfg(test)]
#[path = "../tests/fixture.rs"]
mod fixture;

use std::process::ExitCode;

use editor::Editor;
use options::Options;
use smoke::SmokeConfig;

fn main() -> ExitCode {
    let smoke = match SmokeConfig::from_env() {
        Ok(smoke) => smoke,
        Err(error) => {
            eprintln!("manja: invalid smoke configuration: {error}");
            return ExitCode::from(2);
        }
    };

    let options = match Options::parse(std::env::args_os().skip(1)) {
        Ok(options) => options,
        Err(error) if error.exit_code() == 0 => {
            println!("{error}");
            return ExitCode::SUCCESS;
        }
        Err(error) => {
            eprintln!("manja: {error}");
            return ExitCode::from(error.exit_code());
        }
    };
    let Options { plugin_dir, file } = options;

    let editor = match file {
        Some(path) => match Editor::open_file(&path) {
            Ok(editor) => editor,
            Err(error) => {
                eprintln!("manja: failed to open {}: {error}", path.display());
                return ExitCode::FAILURE;
            }
        },
        None => Editor::new(""),
    };

    match app::run(smoke, editor, plugin_dir) {
        Ok(()) => {
            if let Some(smoke) = smoke {
                println!(
                    "manja: smoke run complete ({} frames, trigger {})",
                    smoke.frames, smoke.trigger
                );
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("manja: {error}");
            ExitCode::FAILURE
        }
    }
}

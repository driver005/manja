//! Manja desktop application entry point.

mod app;
mod clipboard;
mod commands;
mod consts;
mod document;
mod editorview;
mod find;
mod highlight;
mod keymap;
mod prompt;
mod shell;
mod smoke;
mod view;

use std::{path::PathBuf, process::ExitCode};

use editor::Editor;
use smoke::SmokeConfig;

fn main() -> ExitCode {
    let smoke = match SmokeConfig::from_env() {
        Ok(smoke) => smoke,
        Err(error) => {
            eprintln!("manja: invalid smoke configuration: {error}");
            return ExitCode::from(2);
        }
    };

    let editor = match std::env::args_os().nth(1) {
        Some(argument) => {
            let path = PathBuf::from(argument);
            match Editor::open_file(&path) {
                Ok(editor) => editor,
                Err(error) => {
                    eprintln!("manja: failed to open {}: {error}", path.display());
                    return ExitCode::FAILURE;
                }
            }
        }
        None => Editor::new(""),
    };

    match app::run(smoke, editor) {
        Ok(()) => {
            if let Some(smoke) = smoke {
                println!(
                    "manja: smoke run complete ({} frames, trigger {})",
                    smoke.frames,
                    smoke.trigger.name()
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

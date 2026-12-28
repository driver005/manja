//! Manja desktop application entry point.

mod app;
mod commands;
mod shell;
mod smoke;

use std::process::ExitCode;

use smoke::SmokeConfig;

fn main() -> ExitCode {
    let smoke = match SmokeConfig::from_env() {
        Ok(smoke) => smoke,
        Err(error) => {
            eprintln!("manja: invalid smoke configuration: {error}");
            return ExitCode::from(2);
        }
    };

    match app::run(smoke) {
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

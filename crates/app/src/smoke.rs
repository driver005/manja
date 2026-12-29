//! Deterministic smoke-test configuration parsed from the environment.
//!
//! `MANJA_SMOKE_FRAMES=N` enables smoke mode and exits cleanly after `N`
//! rendered frames. `MANJA_SMOKE_TRIGGER` optionally selects which shell path
//! is exercised at the end: `frames` (default), `escape`, `close`, or `boom`.

use crate::consts::MAX_SMOKE_FRAMES;
use crate::error::SmokeConfigError;

mod config;
mod trigger;

pub use config::SmokeConfig;
pub use trigger::SmokeTrigger;

#[cfg(test)]
#[path = "../tests/smoke.rs"]
mod tests;

fn parse_frames(raw: &str) -> Result<usize, SmokeConfigError> {
    let trimmed = raw.trim();
    let frames: usize = trimmed.parse().map_err(|_| {
        SmokeConfigError(format!(
            "MANJA_SMOKE_FRAMES must be an integer between 1 and {MAX_SMOKE_FRAMES}; got {raw:?}"
        ))
    })?;
    if !(1..=MAX_SMOKE_FRAMES).contains(&frames) {
        return Err(SmokeConfigError(format!(
            "MANJA_SMOKE_FRAMES must be between 1 and {MAX_SMOKE_FRAMES}; got {frames}"
        )));
    }
    Ok(frames)
}

fn optional_env(name: &str) -> Result<Option<String>, SmokeConfigError> {
    match std::env::var(name) {
        Ok(value) if value.trim().is_empty() => Ok(None),
        Ok(value) => Ok(Some(value)),
        Err(std::env::VarError::NotPresent) => Ok(None),
        Err(std::env::VarError::NotUnicode(_)) => {
            Err(SmokeConfigError(format!("{name} is not valid UTF-8")))
        }
    }
}

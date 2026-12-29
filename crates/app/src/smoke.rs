//! Deterministic smoke-test configuration parsed from the environment.
//!
//! `MANJA_SMOKE_FRAMES=N` enables smoke mode and exits cleanly after `N`
//! rendered frames. `MANJA_SMOKE_TRIGGER` optionally selects which shell path
//! is exercised at the end: `frames` (default), `escape`, `close`, or `boom`.

use crate::consts::{DEFAULT_SMOKE_FRAMES, MAX_SMOKE_FRAMES};
use crate::error::SmokeConfigError;

pub use crate::types::SmokeTrigger;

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

/// Validated smoke-test configuration.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SmokeConfig {
    /// Number of rendered frames to wait for.
    pub frames: usize,
    /// Exit path to exercise on the final frame.
    pub trigger: SmokeTrigger,
}

impl SmokeConfig {
    /// Creates a validated smoke configuration with the given frame count and
    /// exit trigger.
    pub const fn new(frames: usize, trigger: SmokeTrigger) -> Self {
        Self { frames, trigger }
    }

    /// Drops this value-only smoke configuration.
    #[allow(dead_code)]
    pub const fn destroy(self) {
        let _ = self;
    }

    /// Read `MANJA_SMOKE_FRAMES` and `MANJA_SMOKE_TRIGGER` from the process
    /// environment. Returns `Ok(None)` for normal interactive startup.
    pub fn from_env() -> Result<Option<Self>, SmokeConfigError> {
        let frames = optional_env("MANJA_SMOKE_FRAMES")?;
        let trigger = optional_env("MANJA_SMOKE_TRIGGER")?;
        Self::parse(frames.as_deref(), trigger.as_deref())
    }

    /// Parse raw environment values. Split from [`Self::from_env`] so the
    /// validation rules are unit-testable without mutating the environment.
    pub fn parse(
        frames: Option<&str>,
        trigger: Option<&str>,
    ) -> Result<Option<Self>, SmokeConfigError> {
        let frames = frames.filter(|raw| !raw.trim().is_empty());
        let trigger = trigger.filter(|raw| !raw.trim().is_empty());
        if frames.is_none() && trigger.is_none() {
            return Ok(None);
        }

        let frames = match frames {
            Some(raw) => parse_frames(raw)?,
            None => DEFAULT_SMOKE_FRAMES,
        };
        let trigger = match trigger {
            Some(raw) => raw.trim().parse::<SmokeTrigger>().map_err(|_| {
                SmokeConfigError(format!(
                    "MANJA_SMOKE_TRIGGER must be one of frames, escape, close, boom; got {raw:?}"
                ))
            })?,
            None => SmokeTrigger::Frames,
        };

        Ok(Some(Self::new(frames, trigger)))
    }
}

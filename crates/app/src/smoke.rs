//! Deterministic smoke-test configuration parsed from the environment.
//!
//! `MANJA_SMOKE_FRAMES=N` enables smoke mode and exits cleanly after `N`
//! rendered frames. `MANJA_SMOKE_TRIGGER` optionally selects which shell path
//! is exercised at the end: `frames` (default), `escape`, `close`, or `boom`.

use std::fmt;

/// Maximum accepted frame count, keeping smoke runs bounded.
pub const MAX_SMOKE_FRAMES: usize = 600;

/// Default frame count when `MANJA_SMOKE_TRIGGER` is set without
/// `MANJA_SMOKE_FRAMES`.
pub const DEFAULT_SMOKE_FRAMES: usize = 3;

/// Which shell exit path a smoke run should exercise.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SmokeTrigger {
    /// Close the window after the requested number of frames.
    Frames,
    /// Dispatch the Escape-bound `Quit` action.
    Escape,
    /// Simulate a user closing the window.
    Close,
    /// Dispatch the `boom` fault-injection command.
    Boom,
}

impl SmokeTrigger {
    /// Stable lowercase trigger name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Frames => "frames",
            Self::Escape => "escape",
            Self::Close => "close",
            Self::Boom => "boom",
        }
    }

    /// Parse a trigger name.
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "frames" | "frame" => Some(Self::Frames),
            "escape" => Some(Self::Escape),
            "close" => Some(Self::Close),
            "boom" => Some(Self::Boom),
            _ => None,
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
            Some(raw) => SmokeTrigger::from_name(raw).ok_or_else(|| {
                SmokeConfigError(format!(
                    "MANJA_SMOKE_TRIGGER must be one of frames, escape, close, boom; got {raw:?}"
                ))
            })?,
            None => SmokeTrigger::Frames,
        };

        Ok(Some(Self { frames, trigger }))
    }
}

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

/// Error returned for an invalid smoke-test environment.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SmokeConfigError(String);

impl fmt::Display for SmokeConfigError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for SmokeConfigError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absent_variables_mean_interactive() {
        assert_eq!(SmokeConfig::parse(None, None).unwrap(), None);
        assert_eq!(SmokeConfig::parse(Some("  "), None).unwrap(), None);
    }

    #[test]
    fn frames_only_uses_default_trigger() {
        let config = SmokeConfig::parse(Some("5"), None).unwrap().unwrap();
        assert_eq!(config.frames, 5);
        assert_eq!(config.trigger, SmokeTrigger::Frames);
    }

    #[test]
    fn trigger_only_uses_default_frames() {
        let config = SmokeConfig::parse(None, Some("escape")).unwrap().unwrap();
        assert_eq!(config.frames, DEFAULT_SMOKE_FRAMES);
        assert_eq!(config.trigger, SmokeTrigger::Escape);
    }

    #[test]
    fn all_triggers_parse() {
        for (raw, expected) in [
            ("frames", SmokeTrigger::Frames),
            ("ESCAPE", SmokeTrigger::Escape),
            (" close ", SmokeTrigger::Close),
            ("boom", SmokeTrigger::Boom),
        ] {
            let config = SmokeConfig::parse(Some("2"), Some(raw)).unwrap().unwrap();
            assert_eq!(config.trigger, expected);
        }
    }

    #[test]
    fn invalid_values_are_rejected() {
        assert!(SmokeConfig::parse(Some("0"), None).is_err());
        assert!(SmokeConfig::parse(Some("601"), None).is_err());
        assert!(SmokeConfig::parse(Some("abc"), None).is_err());
        assert!(SmokeConfig::parse(Some("3"), Some("explode")).is_err());
    }

    #[test]
    fn trigger_names_round_trip() {
        for trigger in [
            SmokeTrigger::Frames,
            SmokeTrigger::Escape,
            SmokeTrigger::Close,
            SmokeTrigger::Boom,
        ] {
            assert_eq!(SmokeTrigger::from_name(trigger.name()), Some(trigger));
        }
    }
}

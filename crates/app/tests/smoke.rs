use super::*;
use crate::consts::DEFAULT_SMOKE_FRAMES;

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
        let name: &'static str = trigger.into();
        assert_eq!(name.parse::<SmokeTrigger>().ok(), Some(trigger));
    }
}

#[test]
fn parse_accepts_boundaries_aliases_and_blank_values() {
    let min = SmokeConfig::parse(Some("1"), None).unwrap().unwrap();
    assert_eq!(min.frames, 1);
    assert_eq!(min.trigger, SmokeTrigger::Frames);

    let max = SmokeConfig::parse(Some("600"), None).unwrap().unwrap();
    assert_eq!(max.frames, 600);

    let alias = SmokeConfig::parse(None, Some("frame")).unwrap().unwrap();
    assert_eq!(alias.trigger, SmokeTrigger::Frames);

    let blank = SmokeConfig::parse(Some("2"), Some("   ")).unwrap().unwrap();
    assert_eq!(blank.trigger, SmokeTrigger::Frames);

    let error = SmokeConfig::parse(Some("abc"), None).unwrap_err();
    assert!(error.to_string().contains("MANJA_SMOKE_FRAMES"));
    let error = SmokeConfig::parse(Some("0"), None).unwrap_err();
    assert!(error.to_string().contains("between 1 and 600"));
    let error = SmokeConfig::parse(None, Some("bogus")).unwrap_err();
    assert!(error.to_string().contains("frames, escape, close, boom"));
    assert_eq!(
        " frame ".trim().parse::<SmokeTrigger>().ok(),
        Some(SmokeTrigger::Frames)
    );
    assert_eq!("unknown".parse::<SmokeTrigger>().ok(), None);
}

#[cfg(unix)]
#[test]
fn optional_env_reports_missing_blank_and_non_unicode_values() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;
    use std::sync::{Mutex, PoisonError};

    static ENV_LOCK: Mutex<()> = Mutex::new(());
    let _guard = ENV_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let name = "MANJA_APP_TEST_OPTIONAL_ENV";

    unsafe { std::env::remove_var(name) };
    assert_eq!(optional_env(name).unwrap(), None);

    unsafe { std::env::set_var(name, "   ") };
    assert_eq!(optional_env(name).unwrap(), None);

    unsafe { std::env::set_var(name, " value ") };
    assert_eq!(optional_env(name).unwrap().as_deref(), Some(" value "));

    unsafe { std::env::set_var(name, OsString::from_vec(vec![0x66, 0x80])) };
    let error = optional_env(name).unwrap_err();
    assert_eq!(error.to_string(), format!("{name} is not valid UTF-8"));

    unsafe { std::env::remove_var(name) };
}

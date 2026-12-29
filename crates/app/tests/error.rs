use super::*;

#[test]
fn options_error_display_includes_message_and_usage() {
    let error = OptionsError::new("unknown option --x");
    assert_eq!(
        error.to_string(),
        "unknown option --x (usage: manja --plugins <dir> [FILE])"
    );
    assert!(std::error::Error::source(&error).is_none());
    assert_eq!(error, OptionsError::new("unknown option --x"));
}

#[test]
fn smoke_config_error_display_and_error_source() {
    let error = SmokeConfigError(String::from("bad env"));
    assert_eq!(error.to_string(), "bad env");
    assert!(std::error::Error::source(&error).is_none());
    assert_eq!(error, SmokeConfigError(String::from("bad env")));
}

#[test]
fn clipboard_failure_maps_backend_errors() {
    assert_eq!(
        ClipboardFailure::from_error(ClipboardError::Unavailable),
        ClipboardFailure::Unavailable
    );
    assert_eq!(
        ClipboardFailure::from_error(ClipboardError::Failed(String::from("io"))),
        ClipboardFailure::Failed(String::from("io"))
    );
}

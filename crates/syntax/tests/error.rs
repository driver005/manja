use std::error::Error;

use abi::ManjaStatus;
use syntax::SyntaxError;

#[test]
fn every_error_variant_maps_status_and_formats_display() {
    let cases = [
        (
            SyntaxError::UnknownLanguage("rust".into()),
            ManjaStatus::NOT_FOUND,
            "unknown language: rust",
        ),
        (
            SyntaxError::InvalidDescriptor("bad layout".into()),
            ManjaStatus::INVALID_ARGUMENT,
            "invalid language descriptor: bad layout",
        ),
        (
            SyntaxError::DescriptorAbiMismatch {
                expected: 1,
                actual: 2,
            },
            ManjaStatus::ABI_MISMATCH,
            "language descriptor ABI mismatch: expected major 1, got 2",
        ),
        (
            SyntaxError::GrammarUnavailable {
                language: "rust".into(),
                message: "missing".into(),
            },
            ManjaStatus::INVALID_ARGUMENT,
            "grammar for language `rust` is unavailable: missing",
        ),
        (
            SyntaxError::GrammarAbiMismatch {
                language: "rust".into(),
                minimum: 13,
                maximum: 15,
                actual: 12,
            },
            ManjaStatus::ABI_MISMATCH,
            "grammar for language `rust` reports ABI 12, supported range is 13..=15",
        ),
        (
            SyntaxError::Query {
                language: "rust".into(),
                kind: "highlights",
                message: "invalid node".into(),
            },
            ManjaStatus::INVALID_ARGUMENT,
            "highlights query for language `rust` failed to compile: invalid node",
        ),
        (
            SyntaxError::StaleVersion {
                current: 4,
                requested: 3,
            },
            ManjaStatus::INVALID_ARGUMENT,
            "stale version: session is at 4, caller supplied 3",
        ),
        (
            SyntaxError::InvalidEdit("offset".into()),
            ManjaStatus::INVALID_ARGUMENT,
            "invalid edit: offset",
        ),
        (
            SyntaxError::InvalidRange {
                start: 5,
                end: 2,
                len: 9,
            },
            ManjaStatus::INVALID_ARGUMENT,
            "invalid range 5..2 for text of length 9",
        ),
        (
            SyntaxError::TextLengthMismatch {
                expected: 7,
                actual: 8,
            },
            ManjaStatus::INVALID_ARGUMENT,
            "text length mismatch: expected 7 bytes, got 8",
        ),
        (
            SyntaxError::ParseFailed,
            ManjaStatus::INTERNAL,
            "tree-sitter parse failed",
        ),
        (
            SyntaxError::Highlight("broken".into()),
            ManjaStatus::INTERNAL,
            "highlighting failed: broken",
        ),
    ];

    for (error, status, display) in &cases {
        assert_eq!(error.status_code(), *status);
        assert_eq!(error.to_string(), *display);
        assert!(!format!("{error:?}").is_empty());
        assert!(error.source().is_none());
        assert_eq!(error, &error.clone());
        let boxed: Box<dyn Error + Send + Sync> = Box::new(error.clone());
        assert_eq!(boxed.to_string(), *display);
    }

    assert_ne!(
        SyntaxError::UnknownLanguage("rust".into()),
        SyntaxError::UnknownLanguage("json".into())
    );
    assert_ne!(SyntaxError::ParseFailed, SyntaxError::Highlight("x".into()));
}

#[test]
fn status_ordering_is_grouped_by_severity_mapping() {
    let errors = [
        (SyntaxError::ParseFailed, ManjaStatus::INTERNAL),
        (
            SyntaxError::UnknownLanguage("x".into()),
            ManjaStatus::NOT_FOUND,
        ),
        (
            SyntaxError::DescriptorAbiMismatch {
                expected: 1,
                actual: 1,
            },
            ManjaStatus::ABI_MISMATCH,
        ),
        (
            SyntaxError::InvalidEdit("x".into()),
            ManjaStatus::INVALID_ARGUMENT,
        ),
    ];
    let mut statuses: Vec<i32> = errors
        .iter()
        .map(|(error, _)| error.status_code())
        .collect();
    statuses.sort_unstable();
    let mut expected: Vec<i32> = errors.iter().map(|(_, status)| *status).collect();
    expected.sort_unstable();
    assert_eq!(statuses, expected);
}

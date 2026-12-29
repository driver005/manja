use std::path::PathBuf;

use abi::ManjaStatus;
use runtime::{DocumentError, RuntimeError};

#[test]
fn document_error_status_display_and_conversion() {
    let cases = [
        (
            DocumentError::Unavailable,
            ManjaStatus::UNSUPPORTED,
            "document provider unavailable",
        ),
        (
            DocumentError::DocumentNotFound,
            ManjaStatus::NOT_FOUND,
            "document not found",
        ),
        (
            DocumentError::VersionNotFound,
            ManjaStatus::NOT_FOUND,
            "document version not found",
        ),
        (
            DocumentError::InvalidRange,
            ManjaStatus::INVALID_ARGUMENT,
            "document range is invalid",
        ),
        (
            DocumentError::Failure("disk offline".to_owned()),
            ManjaStatus::INTERNAL,
            "document provider failure: disk offline",
        ),
    ];
    for (error, status, display) in cases {
        assert_eq!(error.status(), status);
        assert_eq!(error.to_string(), display);
        let converted: RuntimeError = error.clone().into();
        assert_eq!(converted, RuntimeError::Document(error.clone()));
        assert_eq!(converted.status(), status);
        assert_eq!(converted.to_string(), display);
        let _: &dyn std::error::Error = &error;
    }
}

#[test]
fn runtime_error_constructors_and_statuses_cover_all_variants() {
    let invalid = RuntimeError::invalid_descriptor(Some("demo"), "field", "bad");
    assert_eq!(
        invalid,
        RuntimeError::InvalidDescriptor {
            plugin: Some("demo".to_owned()),
            field: "field".to_owned(),
            message: "bad".to_owned(),
        }
    );
    assert_eq!(invalid.status(), ManjaStatus::INVALID_ARGUMENT);
    assert_eq!(
        invalid.to_string(),
        "invalid descriptor for plugin demo, field field: bad"
    );
    let invalid_none = RuntimeError::invalid_descriptor(None, "field", "bad");
    assert_eq!(
        invalid_none.to_string(),
        "invalid descriptor, field field: bad"
    );
    let mismatch = RuntimeError::abi_mismatch("subject", "1", "2");
    assert_eq!(
        mismatch,
        RuntimeError::AbiMismatch {
            subject: "subject".to_owned(),
            expected: "1".to_owned(),
            found: "2".to_owned(),
        }
    );
    assert_eq!(mismatch.status(), ManjaStatus::ABI_MISMATCH);
    assert_eq!(
        mismatch.to_string(),
        "ABI mismatch for subject: expected 1, found 2"
    );

    let path = PathBuf::from("/tmp/plugin.toml");
    let lib_path = PathBuf::from("/tmp/libplugin.so");
    let cases = [
        (
            RuntimeError::Manifest {
                path: path.clone(),
                message: "oops".to_owned(),
            },
            ManjaStatus::INVALID_ARGUMENT,
            "manifest /tmp/plugin.toml: oops".to_owned(),
        ),
        (
            RuntimeError::InvalidArgument {
                message: "bad arg".to_owned(),
            },
            ManjaStatus::INVALID_ARGUMENT,
            "invalid argument: bad arg".to_owned(),
        ),
        (
            RuntimeError::ManifestMismatch {
                plugin: "demo".to_owned(),
                field: "id".to_owned(),
                manifest: "a".to_owned(),
                descriptor: "b".to_owned(),
            },
            ManjaStatus::ABI_MISMATCH,
            "manifest mismatch for plugin demo, field id: manifest has a, descriptor has b"
                .to_owned(),
        ),
        (
            RuntimeError::MissingSymbol {
                path: lib_path.clone(),
                symbol: "symbol".to_owned(),
            },
            ManjaStatus::ABI_MISMATCH,
            "/tmp/libplugin.so does not export required symbol symbol".to_owned(),
        ),
        (
            RuntimeError::DuplicatePlugin {
                id: "demo".to_owned(),
            },
            ManjaStatus::ALREADY_EXISTS,
            "duplicate plugin ID demo".to_owned(),
        ),
        (
            RuntimeError::DuplicateLanguage {
                id: "lang".to_owned(),
            },
            ManjaStatus::ALREADY_EXISTS,
            "duplicate language ID lang".to_owned(),
        ),
        (
            RuntimeError::DuplicateSyntaxService,
            ManjaStatus::ALREADY_EXISTS,
            "syntax service already registered".to_owned(),
        ),
        (
            RuntimeError::UnknownPlugin {
                id: "missing".to_owned(),
            },
            ManjaStatus::NOT_FOUND,
            "plugin not registered: missing".to_owned(),
        ),
        (
            RuntimeError::MissingDependency {
                plugin: "demo".to_owned(),
                dependency: "dep".to_owned(),
            },
            ManjaStatus::NOT_FOUND,
            "plugin demo depends on missing plugin dep".to_owned(),
        ),
        (
            RuntimeError::DependencyCycle {
                chain: vec!["a".to_owned(), "b".to_owned(), "a".to_owned()],
            },
            ManjaStatus::INVALID_STATE,
            "plugin dependency cycle: a -> b -> a".to_owned(),
        ),
        (
            RuntimeError::ActivationFailed {
                plugin: "demo".to_owned(),
                status: ManjaStatus::PLUGIN,
            },
            ManjaStatus::PLUGIN,
            "plugin demo activation failed with status -9".to_owned(),
        ),
        (
            RuntimeError::DeactivationFailed {
                plugin: "demo".to_owned(),
                status: ManjaStatus::INTERNAL,
            },
            ManjaStatus::INTERNAL,
            "plugin demo deactivation failed with status -8".to_owned(),
        ),
        (
            RuntimeError::InvalidState {
                message: "stopped".to_owned(),
            },
            ManjaStatus::INVALID_STATE,
            "invalid state: stopped".to_owned(),
        ),
        (
            RuntimeError::LibraryLoad {
                path: lib_path.clone(),
                message: "missing".to_owned(),
            },
            ManjaStatus::INTERNAL,
            "failed to load /tmp/libplugin.so: missing".to_owned(),
        ),
        (
            RuntimeError::PluginStatus {
                plugin: "demo".to_owned(),
                operation: "highlight".to_owned(),
                status: ManjaStatus::LIMIT,
            },
            ManjaStatus::LIMIT,
            "plugin demo operation highlight failed with status -7".to_owned(),
        ),
        (
            RuntimeError::Internal {
                message: "boom".to_owned(),
            },
            ManjaStatus::INTERNAL,
            "internal error: boom".to_owned(),
        ),
    ];
    for (error, status, display) in cases {
        assert_eq!(error.status(), status, "{error:?}");
        assert_eq!(error.to_string(), display);
        let _: &dyn std::error::Error = &error;
    }
}

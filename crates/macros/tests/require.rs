use std::ffi::c_void;

use macros::{Require, Validate};

#[derive(Debug, PartialEq, Eq)]
struct AbiError {
    plugin: Option<String>,
    field: &'static str,
    message: String,
    status: i32,
}

impl AbiError {
    fn with_plugin(self, plugin: impl Into<String>) -> Self {
        Self {
            plugin: Some(plugin.into()),
            ..self
        }
    }
}

struct AbiConvert;

impl AbiConvert {
    fn invalid(field: &'static str, message: String, status: i32) -> AbiError {
        AbiError {
            plugin: None,
            field,
            message,
            status,
        }
    }

    fn valid_plugin_id(value: &str) -> bool {
        !value.is_empty()
            && value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'))
    }
}

struct ManjaStatus;

impl ManjaStatus {
    const INVALID_ARGUMENT: i32 = -1;
}

type Callback = unsafe extern "C" fn() -> i32;
type Grammar = unsafe extern "C" fn() -> *const c_void;

struct Provider;

impl Provider {
    unsafe extern "C" fn activate() -> i32 {
        0
    }

    unsafe extern "C" fn grammar() -> *const c_void {
        std::ptr::dangling::<c_void>()
    }

    unsafe extern "C" fn grammar_null() -> *const c_void {
        std::ptr::null()
    }
}

struct Raw {
    activate: Option<Callback>,
}

#[derive(Require)]
#[require(
    error = "AbiConvert::invalid",
    status = "ManjaStatus::INVALID_ARGUMENT",
    error_type = "AbiError"
)]
#[require(
    callback = "self.raw.activate",
    label = "activate",
    plugin = "self.id.clone()"
)]
#[require(callback = "plain")]
#[require(
    grammar = "self.get_grammar",
    label = "get_grammar",
    message = "custom grammar missing",
    plugin = "self.id.to_owned()"
)]
#[require(grammar = "get_grammar2")]
struct Required {
    id: String,
    raw: Raw,
    plain: Option<Callback>,
    get_grammar: Option<Grammar>,
    get_grammar2: Option<Grammar>,
}

impl Required {
    fn valid() -> Self {
        Self {
            id: "demo.plugin".to_owned(),
            raw: Raw {
                activate: Some(Provider::activate),
            },
            plain: Some(Provider::activate),
            get_grammar: Some(Provider::grammar),
            get_grammar2: Some(Provider::grammar),
        }
    }
}

#[derive(Validate, Require)]
#[validate(
    error = "AbiConvert::invalid",
    status = "ManjaStatus::INVALID_ARGUMENT",
    error_type = "AbiError"
)]
#[require(
    error = "AbiConvert::invalid",
    status = "ManjaStatus::INVALID_ARGUMENT",
    error_type = "AbiError"
)]
struct EmptyRules {
    #[validate(plugin_id)]
    id: String,
}

#[test]
fn require_checks_callbacks_grammar_and_plugin_context() {
    assert_eq!(Required::valid().require(), Ok(()));

    let mut missing_activate = Required::valid();
    missing_activate.raw.activate = None;
    assert_eq!(
        missing_activate.require(),
        Err(AbiError {
            plugin: Some("demo.plugin".to_owned()),
            field: "activate",
            message: "activate function pointer must not be null".to_owned(),
            status: ManjaStatus::INVALID_ARGUMENT,
        })
    );

    let mut missing_plain = Required::valid();
    missing_plain.plain = None;
    assert_eq!(
        missing_plain.require(),
        Err(AbiError {
            plugin: None,
            field: "plain",
            message: "plain function pointer must not be null".to_owned(),
            status: ManjaStatus::INVALID_ARGUMENT,
        })
    );

    let mut missing_grammar = Required::valid();
    missing_grammar.get_grammar = None;
    assert_eq!(
        missing_grammar.require(),
        Err(AbiError {
            plugin: Some("demo.plugin".to_owned()),
            field: "get_grammar",
            message: "custom grammar missing".to_owned(),
            status: ManjaStatus::INVALID_ARGUMENT,
        })
    );

    let mut null_grammar = Required::valid();
    null_grammar.get_grammar = Some(Provider::grammar_null);
    assert_eq!(
        null_grammar.require(),
        Err(AbiError {
            plugin: Some("demo.plugin".to_owned()),
            field: "get_grammar",
            message: "get_grammar must return a non-null pointer".to_owned(),
            status: ManjaStatus::INVALID_ARGUMENT,
        })
    );

    let mut missing_grammar2 = Required::valid();
    missing_grammar2.get_grammar2 = None;
    assert_eq!(
        missing_grammar2.require(),
        Err(AbiError {
            plugin: None,
            field: "get_grammar2",
            message: "get_grammar2 function pointer must not be null".to_owned(),
            status: ManjaStatus::INVALID_ARGUMENT,
        })
    );

    let mut null_grammar2 = Required::valid();
    null_grammar2.get_grammar2 = Some(Provider::grammar_null);
    assert_eq!(
        null_grammar2.require(),
        Err(AbiError {
            plugin: None,
            field: "get_grammar2",
            message: "get_grammar2 must return a non-null pointer".to_owned(),
            status: ManjaStatus::INVALID_ARGUMENT,
        })
    );
}

#[test]
fn validate_and_require_compose_on_one_struct() {
    let valid = EmptyRules {
        id: "demo.plugin".to_owned(),
    };
    assert_eq!(valid.validate(), Ok(()));
    assert_eq!(valid.require(), Ok(()));
    let invalid = EmptyRules {
        id: "bad id".to_owned(),
    };
    assert_eq!(
        invalid.validate(),
        Err(AbiError {
            plugin: None,
            field: "id",
            message: "invalid plugin id \"bad id\"".to_owned(),
            status: ManjaStatus::INVALID_ARGUMENT,
        })
    );
}

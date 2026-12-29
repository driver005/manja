use macros::Validate;

#[derive(Debug, PartialEq, Eq)]
struct SchemaError {
    message: String,
}

impl SchemaError {
    fn schema(message: String) -> Self {
        Self { message }
    }
}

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

    fn valid_semver(value: &str) -> bool {
        let mut parts = value.split('.');
        let (Some(major), Some(minor), Some(patch), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return false;
        };
        [major, minor, patch]
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
    }
}

struct ManjaStatus;

impl ManjaStatus {
    const INVALID_ARGUMENT: i32 = -1;
    const ABI_MISMATCH: i32 = -4;
}

#[derive(Debug, Validate)]
#[validate(error = "SchemaError::schema", error_type = "SchemaError")]
struct SchemaPair {
    #[validate(non_empty)]
    open: String,
    #[validate(non_empty)]
    close: String,
}

#[derive(Debug, Validate)]
#[validate(error = "SchemaError::schema", error_type = "SchemaError")]
struct SchemaThing {
    #[validate(identifier)]
    ident: String,
    #[validate(optional_identifier)]
    maybe_ident: Option<String>,
    #[validate(non_empty, message = "custom empty")]
    name: String,
    #[validate(optional_non_empty)]
    maybe_name: Option<String>,
    #[validate(one_of = ["alpha", "beta"], message = "bad mode")]
    mode: String,
    #[validate(each)]
    pairs: Vec<SchemaPair>,
    #[validate(range, min = 1, max = 5, message = "bad range")]
    count: u32,
}

impl SchemaThing {
    fn valid() -> Self {
        Self {
            ident: "good_1".to_owned(),
            maybe_ident: Some("optional_1".to_owned()),
            name: "name".to_owned(),
            maybe_name: Some("value".to_owned()),
            mode: "alpha".to_owned(),
            pairs: vec![SchemaPair {
                open: "(".to_owned(),
                close: ")".to_owned(),
            }],
            count: 3,
        }
    }
}

#[test]
fn schema_validate_rules_and_overrides() {
    let valid = SchemaThing::valid();
    assert_eq!(valid.validate(), Ok(()));

    let mut bad = SchemaThing::valid();
    bad.ident = "1bad".to_owned();
    assert_eq!(
        bad.validate(),
        Err(SchemaError {
            message: "invalid ident identifier".to_owned(),
        })
    );

    let mut optional = SchemaThing::valid();
    optional.maybe_ident = None;
    assert_eq!(optional.validate(), Ok(()));
    optional.maybe_ident = Some("bad-name".to_owned());
    assert_eq!(
        optional.validate(),
        Err(SchemaError {
            message: "invalid maybe_ident identifier".to_owned(),
        })
    );

    let mut empty = SchemaThing::valid();
    empty.name.clear();
    assert_eq!(
        empty.validate(),
        Err(SchemaError {
            message: "custom empty".to_owned(),
        })
    );

    let mut optional_empty = SchemaThing::valid();
    optional_empty.maybe_name = None;
    assert_eq!(optional_empty.validate(), Ok(()));
    optional_empty.maybe_name = Some(String::new());
    assert_eq!(
        optional_empty.validate(),
        Err(SchemaError {
            message: "maybe_name must not be empty".to_owned(),
        })
    );

    let mut mode = SchemaThing::valid();
    mode.mode = "gamma".to_owned();
    assert_eq!(
        mode.validate(),
        Err(SchemaError {
            message: "bad mode".to_owned(),
        })
    );

    for count in [0, 6] {
        let mut range = SchemaThing::valid();
        range.count = count;
        assert_eq!(
            range.validate(),
            Err(SchemaError {
                message: "bad range".to_owned(),
            })
        );
    }
    for count in [1, 5] {
        let mut range = SchemaThing::valid();
        range.count = count;
        assert_eq!(range.validate(), Ok(()));
    }

    let mut nested = SchemaThing::valid();
    nested.pairs = vec![SchemaPair {
        open: "(".to_owned(),
        close: String::new(),
    }];
    assert_eq!(
        nested.validate(),
        Err(SchemaError {
            message: "close must not be empty".to_owned(),
        })
    );
}

#[derive(Debug)]
struct AbiBracket {
    open: String,
    close: String,
}

#[derive(Debug, Validate)]
#[validate(
    error = "AbiConvert::invalid",
    status = "ManjaStatus::INVALID_ARGUMENT",
    error_type = "AbiError"
)]
struct AbiThing {
    #[validate(plugin_id)]
    plugin_id: String,
    #[validate(semver, plugin = "self.plugin_id.clone()")]
    version: String,
    #[validate(non_empty, field = "wire_name")]
    name: String,
    #[validate(extensions)]
    extensions: Vec<String>,
    #[validate(non_empty_items)]
    filenames: Vec<String>,
    #[validate(non_empty_pairs)]
    brackets: Vec<AbiBracket>,
    #[validate(range, min = 1, max = 5)]
    level: u32,
    #[validate(
        range,
        min = 13,
        max = 15,
        status = "ManjaStatus::ABI_MISMATCH",
        message = "grammar ABI version is not supported"
    )]
    grammar: u32,
}

impl AbiThing {
    fn valid() -> Self {
        Self {
            plugin_id: "demo.plugin".to_owned(),
            version: "1.2.3".to_owned(),
            name: "name".to_owned(),
            extensions: vec!["rs".to_owned()],
            filenames: vec!["Cargo.toml".to_owned()],
            brackets: vec![AbiBracket {
                open: "(".to_owned(),
                close: ")".to_owned(),
            }],
            level: 3,
            grammar: 15,
        }
    }
}

#[test]
fn abi_validate_rules_defaults_overrides_and_plugin_context() {
    assert_eq!(AbiThing::valid().validate(), Ok(()));

    let mut bad_id = AbiThing::valid();
    bad_id.plugin_id = "bad id".to_owned();
    assert_eq!(
        bad_id.validate(),
        Err(AbiError {
            plugin: None,
            field: "plugin_id",
            message: "invalid plugin id \"bad id\"".to_owned(),
            status: ManjaStatus::INVALID_ARGUMENT,
        })
    );

    let mut bad_version = AbiThing::valid();
    bad_version.version = "bad".to_owned();
    assert_eq!(
        bad_version.validate(),
        Err(AbiError {
            plugin: Some("demo.plugin".to_owned()),
            field: "version",
            message: "invalid plugin version \"bad\"".to_owned(),
            status: ManjaStatus::INVALID_ARGUMENT,
        })
    );

    let mut empty_name = AbiThing::valid();
    empty_name.name.clear();
    assert_eq!(
        empty_name.validate(),
        Err(AbiError {
            plugin: None,
            field: "wire_name",
            message: "name must not be empty".to_owned(),
            status: ManjaStatus::INVALID_ARGUMENT,
        })
    );

    let mut bad_extension = AbiThing::valid();
    bad_extension.extensions = vec![".rs".to_owned()];
    assert_eq!(
        bad_extension.validate(),
        Err(AbiError {
            plugin: None,
            field: "extensions",
            message: "extensions contains an invalid extension".to_owned(),
            status: ManjaStatus::INVALID_ARGUMENT,
        })
    );

    let mut empty_filename = AbiThing::valid();
    empty_filename.filenames = vec![String::new()];
    assert_eq!(
        empty_filename.validate(),
        Err(AbiError {
            plugin: None,
            field: "filenames",
            message: "filenames entries must not be empty".to_owned(),
            status: ManjaStatus::INVALID_ARGUMENT,
        })
    );

    let mut empty_bracket = AbiThing::valid();
    empty_bracket.brackets = vec![AbiBracket {
        open: String::new(),
        close: ")".to_owned(),
    }];
    assert_eq!(
        empty_bracket.validate(),
        Err(AbiError {
            plugin: None,
            field: "brackets",
            message: "brackets pairs must have non-empty open and close delimiters".to_owned(),
            status: ManjaStatus::INVALID_ARGUMENT,
        })
    );

    for level in [0, 6] {
        let mut bad_level = AbiThing::valid();
        bad_level.level = level;
        assert_eq!(
            bad_level.validate(),
            Err(AbiError {
                plugin: None,
                field: "level",
                message: "level must be between 1 and 5".to_owned(),
                status: ManjaStatus::INVALID_ARGUMENT,
            })
        );
    }

    let mut bad_grammar = AbiThing::valid();
    bad_grammar.grammar = 12;
    assert_eq!(
        bad_grammar.validate(),
        Err(AbiError {
            plugin: None,
            field: "grammar",
            message: "grammar ABI version is not supported".to_owned(),
            status: ManjaStatus::ABI_MISMATCH,
        })
    );
}

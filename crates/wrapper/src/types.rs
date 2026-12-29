//! Schema data types for the ABI definition.

use std::collections::HashSet;

use macros::Validate;
use serde::Deserialize;

use crate::error::GeneratorError;

/// Parsed CLI subcommand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::Subcommand)]
pub(crate) enum Command {
    /// Render generated files into the workspace.
    Generate,
    /// Verify checked-in generated files match the schema.
    Check,
}

/// Constant literal value.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum ConstantValue {
    /// Integer literal.
    Int(i64),
    /// String literal.
    Str(String),
}

/// Scalar ABI leaf types.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scalar {
    /// `uint8_t`.
    U8,
    /// `int32_t`.
    I32,
    /// `uint32_t`.
    U32,
    /// `uint64_t`.
    U64,
    /// `size_t`.
    Usize,
    /// `char`.
    CChar,
    /// `void`.
    CVoid,
}

/// One named scalar type alias.
#[derive(Debug, Clone, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
#[validate(error = "GeneratorError::schema", error_type = "GeneratorError")]
pub struct TypeAliasDef {
    /// Alias name in both C and Rust.
    #[validate(identifier, message = "invalid alias name")]
    pub name: String,
    /// Underlying type.
    #[serde(rename = "type")]
    #[validate(non_empty, message = "empty alias type")]
    pub abi_type: String,
    /// Documentation comment.
    pub doc: String,
}

impl TypeAliasDef {
    /// Creates a type alias with its name, underlying ABI type spelling, and documentation.
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        abi_type: impl Into<String>,
        doc: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            abi_type: abi_type.into(),
            doc: doc.into(),
        }
    }

    /// Consumes the definition; it is a pure value with no external resources.
    pub fn destroy(self) {}
}

/// One function-pointer callback typedef.
#[derive(Debug, Clone, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
#[validate(error = "GeneratorError::schema", error_type = "GeneratorError")]
pub struct CallbackDef {
    /// Typedef/alias name in both C and Rust.
    #[validate(identifier, message = "invalid callback name")]
    pub name: String,
    /// Documentation comment.
    pub doc: String,
    /// Return type, or `void`.
    #[validate(non_empty, message = "empty callback return type")]
    pub returns: String,
    /// Parameter list in order.
    #[serde(default)]
    #[validate(each)]
    pub params: Vec<ParamDef>,
}

impl CallbackDef {
    /// Creates a callback definition with its typedef name, documentation, return type, and
    /// parameter list.
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        doc: impl Into<String>,
        returns: impl Into<String>,
        params: Vec<ParamDef>,
    ) -> Self {
        Self {
            name: name.into(),
            doc: doc.into(),
            returns: returns.into(),
            params,
        }
    }

    /// Consumes the definition; it is a pure value with no external resources.
    pub fn destroy(self) {}
}

/// One ABI-wide constant.
#[derive(Debug, Clone, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
#[validate(error = "GeneratorError::schema", error_type = "GeneratorError")]
pub struct Constant {
    /// Rust associated constant group (`PluginAbi`).
    #[validate(identifier, message = "invalid constant name")]
    #[validate(one_of = ["PluginAbi"], message = "unsupported constant group")]
    pub group: String,
    /// Rust constant name.
    #[validate(identifier, message = "invalid constant name")]
    pub name: String,
    /// C macro name when emitted in the header.
    #[serde(default)]
    #[validate(optional_identifier, message = "invalid C macro name")]
    pub c_name: Option<String>,
    /// Constant kind: `int`, `bytes`, or `header_text`.
    #[validate(one_of = ["int", "bytes", "header_text"], message = "unknown constant kind")]
    pub kind: String,
    /// Rust scalar type for integer constants.
    #[serde(default)]
    pub rust_type: Option<String>,
    /// Integer or string value.
    #[serde(default)]
    pub value: Option<ConstantValue>,
    /// C integer suffix such as `u`.
    #[serde(default)]
    pub c_suffix: Option<String>,
    /// Documentation comment.
    pub doc: String,
}

impl Constant {
    /// Creates a constant with its group, name, kind, and documentation; optional C and Rust
    /// emission details start unset.
    #[must_use]
    pub fn new(
        group: impl Into<String>,
        name: impl Into<String>,
        kind: impl Into<String>,
        doc: impl Into<String>,
    ) -> Self {
        Self {
            group: group.into(),
            name: name.into(),
            c_name: None,
            kind: kind.into(),
            rust_type: None,
            value: None,
            c_suffix: None,
            doc: doc.into(),
        }
    }

    /// Consumes the constant; it is a pure value with no external resources.
    pub fn destroy(self) {}
}

/// One struct field.
#[derive(Debug, Clone, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
#[validate(error = "GeneratorError::schema", error_type = "GeneratorError")]
pub struct FieldDef {
    /// Field name.
    #[validate(identifier, message = "invalid field name")]
    pub name: String,
    /// Field type.
    #[serde(rename = "type")]
    #[validate(non_empty, message = "empty field type")]
    pub abi_type: String,
    /// Optional field documentation.
    #[serde(default)]
    pub doc: String,
}

impl FieldDef {
    /// Creates a field definition with its name, ABI type spelling, and documentation.
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        abi_type: impl Into<String>,
        doc: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            abi_type: abi_type.into(),
            doc: doc.into(),
        }
    }

    /// Consumes the definition; it is a pure value with no external resources.
    pub fn destroy(self) {}
}

/// One generated handler/glue interface.
#[derive(Debug, Clone, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
#[validate(error = "GeneratorError::schema", error_type = "GeneratorError")]
pub struct InterfaceDef {
    /// Interface identifier.
    #[validate(identifier, message = "invalid interface names")]
    pub name: String,
    /// Struct whose callback fields are mapped.
    #[validate(identifier, message = "invalid interface names")]
    pub struct_name: String,
    /// Struct field holding the raw handler context pointer.
    #[validate(identifier, message = "invalid interface names")]
    pub context_field: String,
    /// Generated trait name.
    #[validate(identifier, message = "invalid interface names")]
    pub trait_name: String,
    /// Generated glue struct name.
    #[validate(identifier, message = "invalid interface names")]
    pub glue_name: String,
    /// Documentation comment for the trait.
    pub doc: String,
    /// Callback field mappings in struct/vtable order.
    #[validate(each)]
    pub callbacks: Vec<InterfaceCallback>,
    /// Optional generated call enum name for generic `ServiceVtable` dispatch.
    #[serde(default)]
    #[validate(optional_identifier, message = "invalid service call/reply enum names")]
    pub call_enum: Option<String>,
    /// Optional generated reply enum name for generic `ServiceVtable` dispatch.
    #[serde(default)]
    #[validate(optional_identifier, message = "invalid service call/reply enum names")]
    pub reply_enum: Option<String>,
    /// Whether multiple service providers may be active at once.
    #[serde(default)]
    pub multiple: bool,
}

impl InterfaceDef {
    /// Creates an interface definition with its identifiers, documentation, and callback mappings.
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        struct_name: impl Into<String>,
        context_field: impl Into<String>,
        trait_name: impl Into<String>,
        glue_name: impl Into<String>,
        doc: impl Into<String>,
        callbacks: Vec<InterfaceCallback>,
    ) -> Self {
        Self {
            name: name.into(),
            struct_name: struct_name.into(),
            context_field: context_field.into(),
            trait_name: trait_name.into(),
            glue_name: glue_name.into(),
            doc: doc.into(),
            callbacks,
            call_enum: None,
            reply_enum: None,
            multiple: false,
        }
    }

    /// Consumes the definition; it is a pure value with no external resources.
    pub fn destroy(self) {}
}

/// Mapping of one callback field to a handler trait method.
#[derive(Debug, Clone, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
#[validate(error = "GeneratorError::schema", error_type = "GeneratorError")]
pub struct InterfaceCallback {
    /// Struct callback field name.
    #[validate(identifier, message = "invalid interface callback field")]
    pub field: String,
    /// Callback typedef name.
    #[validate(identifier, message = "invalid interface callback type")]
    pub callback: String,
    /// Trait method name.
    #[validate(identifier, message = "invalid method")]
    pub method: String,
    /// Panic policy: `error` (i32 returns INTERNAL) or `ignore` (void).
    #[validate(one_of = ["error", "ignore"], message = "unknown panic policy")]
    pub panic: String,
    /// Documentation comment for the trait method.
    pub doc: String,
    /// Optional generic service call/reply marshalling metadata.
    #[serde(default)]
    pub call: Option<ServiceCallDef>,
}

impl InterfaceCallback {
    /// Creates a callback mapping with its field, callback typedef, method, panic policy, and
    /// documentation.
    #[must_use]
    pub fn new(
        field: impl Into<String>,
        callback: impl Into<String>,
        method: impl Into<String>,
        panic: impl Into<String>,
        doc: impl Into<String>,
    ) -> Self {
        Self {
            field: field.into(),
            callback: callback.into(),
            method: method.into(),
            panic: panic.into(),
            doc: doc.into(),
            call: None,
        }
    }

    /// Consumes the mapping; it is a pure value with no external resources.
    pub fn destroy(self) {}
}

/// Generic service call marshalling metadata for one interface callback.
#[derive(Debug, Clone, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
#[validate(error = "GeneratorError::schema", error_type = "GeneratorError")]
pub struct ServiceCallDef {
    /// Generated call enum variant name.
    #[validate(identifier, message = "invalid call variant")]
    pub variant: String,
    /// Optional callback parameter receiving the `ManjaHostApiV1` pointer.
    #[serde(default)]
    #[validate(optional_identifier, message = "invalid host_param")]
    pub host_param: Option<String>,
    /// Missing-callback policy: `error` (default) or `ok` for best-effort cleanup calls.
    #[serde(default)]
    #[validate(one_of = ["error", "ok"], message = "unknown missing policy")]
    pub missing: Option<String>,
    /// Request argument conversions in call field order.
    #[serde(default)]
    #[validate(each)]
    pub args: Vec<ServiceArgDef>,
    /// Reply conversion specification.
    pub reply: ServiceReplyDef,
}

impl ServiceCallDef {
    /// Creates a service call definition with its call variant and reply specification.
    #[must_use]
    pub fn new(variant: impl Into<String>, reply: ServiceReplyDef) -> Self {
        Self {
            variant: variant.into(),
            host_param: None,
            missing: None,
            args: Vec::new(),
            reply,
        }
    }

    /// Consumes the definition; it is a pure value with no external resources.
    pub fn destroy(self) {}
}

/// Request argument conversion from callback parameters into a call enum field.
#[derive(Debug, Clone, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
#[validate(error = "GeneratorError::schema", error_type = "GeneratorError")]
pub struct ServiceArgDef {
    /// Callback parameter name.
    #[validate(identifier, message = "invalid arg names")]
    pub param: String,
    /// Generated call enum field name.
    #[validate(identifier, message = "invalid arg names")]
    pub field: String,
    /// Conversion kind: `string`, `copy`, or `ref`.
    #[validate(one_of = ["string", "copy", "ref"], message = "has unknown kind")]
    pub kind: String,
}

impl ServiceArgDef {
    /// Creates a service argument conversion definition.
    #[must_use]
    pub fn new(
        param: impl Into<String>,
        field: impl Into<String>,
        kind: impl Into<String>,
    ) -> Self {
        Self {
            param: param.into(),
            field: field.into(),
            kind: kind.into(),
        }
    }

    /// Consumes the definition; it is a pure value with no external resources.
    pub fn destroy(self) {}
}

/// Reply conversion specification for one generated service call.
#[derive(Debug, Clone, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
#[validate(error = "GeneratorError::schema", error_type = "GeneratorError")]
pub struct ServiceReplyDef {
    /// Generated reply enum variant name.
    #[validate(identifier, message = "invalid reply variant")]
    pub variant: String,
    /// Reply kind: `done`, `out`, or `buffer`.
    #[validate(
        one_of = ["done", "out", "buffer"],
        message = "has unknown reply kind"
    )]
    pub kind: String,
    /// Out-parameter callback parameter for kind `out`.
    #[serde(default)]
    #[validate(optional_identifier, message = "invalid reply param")]
    pub param: Option<String>,
    /// Buffer callback parameter for kind `buffer`.
    #[serde(default)]
    #[validate(optional_identifier, message = "invalid reply param")]
    pub buffer_param: Option<String>,
    /// Capacity argument callback parameter for kind `buffer`.
    #[serde(default)]
    #[validate(optional_identifier, message = "invalid reply param")]
    pub capacity_param: Option<String>,
    /// Written-length callback parameter for kind `buffer`.
    #[serde(default)]
    #[validate(optional_identifier, message = "invalid reply param")]
    pub written_param: Option<String>,
}

impl ServiceReplyDef {
    /// Creates a service reply specification with its variant name and reply kind.
    #[must_use]
    pub fn new(variant: impl Into<String>, kind: impl Into<String>) -> Self {
        Self {
            variant: variant.into(),
            kind: kind.into(),
            param: None,
            buffer_param: None,
            capacity_param: None,
            written_param: None,
        }
    }

    /// Consumes the definition; it is a pure value with no external resources.
    pub fn destroy(self) {}
}

/// One callback parameter.
#[derive(Debug, Clone, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
#[validate(error = "GeneratorError::schema", error_type = "GeneratorError")]
pub struct ParamDef {
    /// Parameter name.
    #[validate(identifier, message = "invalid parameter name")]
    pub name: String,
    /// ABI-safe type.
    #[serde(rename = "type")]
    #[validate(non_empty, message = "empty parameter type")]
    pub abi_type: String,
    /// Marks the raw handler context pointer excluded from trait methods.
    #[serde(default)]
    pub context: bool,
}

impl ParamDef {
    /// Creates a non-context parameter with its name and ABI type spelling.
    #[must_use]
    pub fn new(name: impl Into<String>, abi_type: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            abi_type: abi_type.into(),
            context: false,
        }
    }

    /// Consumes the definition; it is a pure value with no external resources.
    pub fn destroy(self) {}
}

/// One status code.
#[derive(Debug, Clone, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
#[validate(error = "GeneratorError::schema", error_type = "GeneratorError")]
pub struct StatusCode {
    /// Rust `ManjaStatus` constant name.
    #[validate(identifier, message = "invalid status name")]
    pub name: String,
    /// C macro name.
    #[validate(identifier, message = "invalid status C macro")]
    pub c_name: String,
    /// Numeric status code.
    pub value: i32,
    /// Documentation comment.
    pub doc: String,
}

impl StatusCode {
    /// Creates a status code with its Rust name, C macro name, numeric value, and documentation.
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        c_name: impl Into<String>,
        value: i32,
        doc: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            c_name: c_name.into(),
            value,
            doc: doc.into(),
        }
    }

    /// Consumes the status code; it is a pure value with no external resources.
    pub fn destroy(self) {}
}

/// One struct definition in exact field order.
#[derive(Debug, Clone, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
#[validate(error = "GeneratorError::schema", error_type = "GeneratorError")]
pub struct StructDef {
    /// Struct name in both C and Rust.
    #[validate(identifier, message = "invalid struct name")]
    pub name: String,
    /// Documentation comment.
    pub doc: String,
    /// Rust derives for the generated `#[repr(C)]` struct.
    #[serde(default)]
    pub rust_derives: Vec<String>,
    /// Generated helper templates (`empty`, `manja_string`, etc.).
    #[serde(default)]
    pub helpers: Vec<String>,
    /// Fields in exact layout order.
    #[validate(each)]
    pub fields: Vec<FieldDef>,
}

impl StructDef {
    /// Creates a struct definition with its name, documentation, and ordered fields; derives and
    /// helper templates start empty.
    #[must_use]
    pub fn new(name: impl Into<String>, doc: impl Into<String>, fields: Vec<FieldDef>) -> Self {
        Self {
            name: name.into(),
            doc: doc.into(),
            rust_derives: Vec::new(),
            helpers: Vec::new(),
            fields,
        }
    }

    /// Consumes the definition; it is a pure value with no external resources.
    pub fn destroy(self) {}
}

/// One schema-driven Rust owned-struct conversion definition.
#[derive(Debug, Clone, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
#[validate(error = "GeneratorError::schema", error_type = "GeneratorError")]
pub struct RustStructDef {
    /// Generated owned Rust struct name.
    #[validate(identifier, message = "invalid rust struct name")]
    pub name: String,
    /// Source C ABI struct name.
    #[validate(identifier, message = "invalid rust struct source")]
    pub source: String,
    /// Documentation comment for the generated owned struct.
    #[serde(default)]
    pub doc: String,
    /// Optional field holding the copied raw source descriptor.
    #[serde(default)]
    #[validate(optional_identifier, message = "invalid raw_field")]
    pub raw_field: Option<String>,
    /// Optional first field supplying plugin context for error attribution.
    #[serde(default)]
    #[validate(optional_identifier, message = "invalid context_field")]
    pub context_field: Option<String>,
    /// Whether the source descriptor carries a validated ABI header.
    #[serde(default = "RustStructDef::default_header")]
    pub header: bool,
    /// Human-readable target label used in header errors.
    #[validate(non_empty, message = "missing a target label")]
    pub target: String,
    /// Rust derives for the generated owned struct.
    #[serde(default)]
    pub derives: Vec<String>,
    /// Owned fields copied from the source ABI struct.
    #[validate(each)]
    pub fields: Vec<RustFieldDef>,
    /// Field validation rules run once in `validate`.
    #[serde(default)]
    #[validate(each)]
    pub validate: Vec<RustValidateDef>,
    /// Required-callback rules run once in `require`.
    #[serde(default)]
    #[validate(each)]
    pub require: Vec<RustRequireDef>,
}

impl RustStructDef {
    /// Default for the optional `header` flag.
    #[must_use]
    pub fn default_header() -> bool {
        true
    }

    /// Creates a Rust owned-struct definition with its name, source ABI struct, target label, and
    /// ordered fields; optional metadata and rules start empty and the ABI header defaults on.
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        source: impl Into<String>,
        target: impl Into<String>,
        fields: Vec<RustFieldDef>,
    ) -> Self {
        Self {
            name: name.into(),
            source: source.into(),
            doc: String::new(),
            raw_field: None,
            context_field: None,
            header: true,
            target: target.into(),
            derives: Vec::new(),
            fields,
            validate: Vec::new(),
            require: Vec::new(),
        }
    }

    /// Consumes the definition; it is a pure value with no external resources.
    pub fn destroy(self) {}
}

/// One copied field of a schema-driven Rust owned struct.
#[derive(Debug, Clone, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
#[validate(error = "GeneratorError::schema", error_type = "GeneratorError")]
pub struct RustFieldDef {
    /// Field name on the generated owned struct.
    #[validate(identifier, message = "invalid field name")]
    pub name: String,
    /// Source field name on the ABI struct.
    #[validate(identifier, message = "invalid source field name")]
    pub from: String,
    /// Conversion kind: `string`, `strings`, `structs`, or `copy`.
    #[validate(
        one_of = ["string", "strings", "structs", "copy"],
        message = "has unknown kind"
    )]
    pub kind: String,
    /// Source array count field for `strings` and `structs`.
    #[serde(default)]
    #[validate(optional_identifier, message = "invalid count field")]
    pub count: Option<String>,
    /// Referenced Rust owned struct for `structs`.
    #[serde(default)]
    #[validate(optional_identifier, message = "invalid item reference")]
    pub item: Option<String>,
    /// Documentation comment for the generated field.
    #[serde(default)]
    pub doc: String,
}

impl RustFieldDef {
    /// Creates a copied-field definition with its owned name, source field, conversion kind, and
    /// documentation; count and item references start unset.
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        from: impl Into<String>,
        kind: impl Into<String>,
        doc: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            from: from.into(),
            kind: kind.into(),
            count: None,
            item: None,
            doc: doc.into(),
        }
    }

    /// Consumes the definition; it is a pure value with no external resources.
    pub fn destroy(self) {}
}

/// One validation rule executed by a generated owned struct's `validate` method.
#[derive(Debug, Clone, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
#[validate(error = "GeneratorError::schema", error_type = "GeneratorError")]
pub struct RustValidateDef {
    /// Owned field validated by the rule.
    #[validate(identifier, message = "invalid validate field")]
    pub field: String,
    /// Rule name: `plugin_id`, `semver`, `non_empty`, `extensions`, `non_empty_items`,
    /// `non_empty_pairs`, or `range`.
    #[validate(
        one_of = [
            "plugin_id",
            "semver",
            "non_empty",
            "extensions",
            "non_empty_items",
            "non_empty_pairs",
            "range"
        ],
        message = "unknown validation rule"
    )]
    pub rule: String,
    /// Optional ABI field label reported in errors instead of `field`.
    #[serde(default)]
    #[validate(optional_identifier, message = "invalid error_field")]
    pub error_field: Option<String>,
    /// Optional fixed error message instead of the rule default.
    #[serde(default)]
    #[validate(optional_non_empty, message = "has empty message")]
    pub message: Option<String>,
    /// Optional C ABI status name reported in errors.
    #[serde(default)]
    #[validate(optional_identifier, message = "invalid status reference")]
    pub status: Option<String>,
    /// Inclusive lower bound for `range`.
    #[serde(default)]
    pub min: Option<u32>,
    /// Inclusive upper bound for `range`.
    #[serde(default)]
    pub max: Option<u32>,
}

impl RustValidateDef {
    /// Creates a field validation rule with its field and rule names; overrides and bounds start
    /// unset.
    #[must_use]
    pub fn new(field: impl Into<String>, rule: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            rule: rule.into(),
            error_field: None,
            message: None,
            status: None,
            min: None,
            max: None,
        }
    }

    /// Consumes the rule; it is a pure value with no external resources.
    pub fn destroy(self) {}
}

/// One required-callback rule executed by a generated owned struct's `require` method.
#[derive(Debug, Clone, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
#[validate(error = "GeneratorError::schema", error_type = "GeneratorError")]
pub struct RustRequireDef {
    /// Owned or raw source callback field checked by the rule.
    #[validate(identifier, message = "invalid require field")]
    pub field: String,
    /// Rule name: `callback` or `grammar`.
    #[validate(one_of = ["callback", "grammar"], message = "unknown require rule")]
    pub rule: String,
    /// Optional fixed error message instead of the rule default.
    #[serde(default)]
    #[validate(optional_non_empty, message = "has empty message")]
    pub message: Option<String>,
}

impl RustRequireDef {
    /// Creates a required-callback rule with its field and rule names; the message override starts
    /// unset.
    #[must_use]
    pub fn new(field: impl Into<String>, rule: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            rule: rule.into(),
            message: None,
        }
    }

    /// Consumes the rule; it is a pure value with no external resources.
    pub fn destroy(self) {}
}

/// Names of every declared ABI type that can be referenced by name.
#[derive(Debug, Clone)]
pub(crate) struct NameTables<'a> {
    /// Declared struct names.
    pub(crate) structs: HashSet<&'a str>,
    /// Declared alias names.
    pub(crate) aliases: HashSet<&'a str>,
    /// Declared callback names.
    pub(crate) callbacks: HashSet<&'a str>,
}

impl<'a> NameTables<'a> {
    /// Creates empty name tables.
    #[must_use]
    pub(crate) fn new() -> Self {
        Self {
            structs: HashSet::new(),
            aliases: HashSet::new(),
            callbacks: HashSet::new(),
        }
    }

    /// Consumes the tables; they are a pure index with no external resources.
    #[allow(dead_code)]
    pub(crate) fn destroy(self) {}
}

//! Schema data types for the ABI definition.

use std::collections::HashSet;

use serde::Deserialize;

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
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypeAliasDef {
    /// Alias name in both C and Rust.
    pub name: String,
    /// Underlying type.
    #[serde(rename = "type")]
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
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CallbackDef {
    /// Typedef/alias name in both C and Rust.
    pub name: String,
    /// Documentation comment.
    pub doc: String,
    /// Return type, or `void`.
    pub returns: String,
    /// Parameter list in order.
    #[serde(default)]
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
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Constant {
    /// Rust associated constant group (`PluginAbi`).
    pub group: String,
    /// Rust constant name.
    pub name: String,
    /// C macro name when emitted in the header.
    #[serde(default)]
    pub c_name: Option<String>,
    /// Constant kind: `int`, `bytes`, or `header_text`.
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
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldDef {
    /// Field name.
    pub name: String,
    /// Field type.
    #[serde(rename = "type")]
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
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InterfaceDef {
    /// Interface identifier.
    pub name: String,
    /// Struct whose callback fields are mapped.
    pub struct_name: String,
    /// Struct field holding the raw handler context pointer.
    pub context_field: String,
    /// Generated trait name.
    pub trait_name: String,
    /// Generated glue struct name.
    pub glue_name: String,
    /// Documentation comment for the trait.
    pub doc: String,
    /// Callback field mappings in struct/vtable order.
    pub callbacks: Vec<InterfaceCallback>,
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
        }
    }

    /// Consumes the definition; it is a pure value with no external resources.
    pub fn destroy(self) {}
}

/// Mapping of one callback field to a handler trait method.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InterfaceCallback {
    /// Struct callback field name.
    pub field: String,
    /// Callback typedef name.
    pub callback: String,
    /// Trait method name.
    pub method: String,
    /// Panic policy: `error` (i32 returns INTERNAL) or `ignore` (void).
    pub panic: String,
    /// Documentation comment for the trait method.
    pub doc: String,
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
        }
    }

    /// Consumes the mapping; it is a pure value with no external resources.
    pub fn destroy(self) {}
}

/// One callback parameter.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParamDef {
    /// Parameter name.
    pub name: String,
    /// ABI-safe type.
    #[serde(rename = "type")]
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
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatusCode {
    /// Rust `ManjaStatus` constant name.
    pub name: String,
    /// C macro name.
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
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StructDef {
    /// Struct name in both C and Rust.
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
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RustStructDef {
    /// Generated owned Rust struct name.
    pub name: String,
    /// Source C ABI struct name.
    pub source: String,
    /// Documentation comment for the generated owned struct.
    #[serde(default)]
    pub doc: String,
    /// Optional field holding the copied raw source descriptor.
    #[serde(default)]
    pub raw_field: Option<String>,
    /// Optional first field supplying plugin context for error attribution.
    #[serde(default)]
    pub context_field: Option<String>,
    /// Whether the source descriptor carries a validated ABI header.
    #[serde(default = "RustStructDef::default_header")]
    pub header: bool,
    /// Human-readable target label used in header errors.
    pub target: String,
    /// Rust derives for the generated owned struct.
    #[serde(default)]
    pub derives: Vec<String>,
    /// Owned fields copied from the source ABI struct.
    pub fields: Vec<RustFieldDef>,
    /// Field validation rules run once in `validate`.
    #[serde(default)]
    pub validate: Vec<RustValidateDef>,
    /// Required-callback rules run once in `require`.
    #[serde(default)]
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
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RustFieldDef {
    /// Field name on the generated owned struct.
    pub name: String,
    /// Source field name on the ABI struct.
    pub from: String,
    /// Conversion kind: `string`, `strings`, `structs`, or `copy`.
    pub kind: String,
    /// Source array count field for `strings` and `structs`.
    #[serde(default)]
    pub count: Option<String>,
    /// Referenced Rust owned struct for `structs`.
    #[serde(default)]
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
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RustValidateDef {
    /// Owned field validated by the rule.
    pub field: String,
    /// Rule name: `plugin_id`, `semver`, `non_empty`, `extensions`, `non_empty_items`,
    /// `non_empty_pairs`, or `range`.
    pub rule: String,
    /// Optional ABI field label reported in errors instead of `field`.
    #[serde(default)]
    pub error_field: Option<String>,
    /// Optional fixed error message instead of the rule default.
    #[serde(default)]
    pub message: Option<String>,
    /// Optional C ABI status name reported in errors.
    #[serde(default)]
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
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RustRequireDef {
    /// Owned or raw source callback field checked by the rule.
    pub field: String,
    /// Rule name: `callback` or `grammar`.
    pub rule: String,
    /// Optional fixed error message instead of the rule default.
    #[serde(default)]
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

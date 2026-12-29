//! Schema data types for the ABI definition.

use std::collections::HashSet;

use serde::Deserialize;

/// Parsed CLI subcommand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Command {
    /// Render generated files into the workspace.
    Generate,
    /// Verify checked-in generated files match the schema.
    Check,
    /// Print command-line usage.
    Help,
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

pub(crate) struct NameTables<'a> {
    pub(crate) structs: HashSet<&'a str>,
    pub(crate) aliases: HashSet<&'a str>,
    pub(crate) callbacks: HashSet<&'a str>,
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

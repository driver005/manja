//! ABI schema model, parsing, and validation.

use std::collections::HashSet;
use std::path::Path;

use serde::Deserialize;

use crate::error::GeneratorError;

/// Root schema document from `abi/plugin.v1.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Schema {
    /// Schema format version.
    pub schema_version: u32,
    /// C include guard for the generated header.
    pub header_guard: String,
    /// Generated output paths relative to the workspace root.
    pub outputs: Outputs,
    /// ABI-wide constants rendered as C macros and Rust associated constants.
    #[serde(default)]
    pub constants: Vec<Constant>,
    /// Status codes rendered as C macros and `ManjaStatus` constants.
    #[serde(default)]
    pub status_codes: Vec<StatusCode>,
    /// Named scalar aliases.
    #[serde(default)]
    pub aliases: Vec<TypeAliasDef>,
    /// Function-pointer callback typedefs.
    #[serde(default)]
    pub callbacks: Vec<CallbackDef>,
    /// C ABI structs in exact field/layout order.
    #[serde(default)]
    pub structs: Vec<StructDef>,
    /// Callback-to-handler interface mappings for generated glue.
    #[serde(default)]
    pub interfaces: Vec<InterfaceDef>,
}

/// Output paths relative to the workspace root.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Outputs {
    /// C header path.
    pub header: String,
    /// Generated Rust contract crate root.
    pub rust_lib: String,
    /// Generated Rust glue module.
    pub rust_glue: String,
    /// Generated Rust tests module.
    pub rust_tests: String,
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

/// Constant literal value.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum ConstantValue {
    /// Integer literal.
    Int(i64),
    /// String literal.
    Str(String),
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

/// Parsed ABI type expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AbiType {
    /// `void` (only valid as callback return type).
    Void,
    /// Scalar leaf.
    Scalar(Scalar),
    /// Pointer layer.
    Pointer {
        /// True for `*mut`, false for `*const`.
        mutable: bool,
        /// Pointee type.
        target: Box<AbiType>,
    },
    /// Named struct, alias, or callback resolved against the schema.
    Named(String),
}

impl AbiType {
    /// Parses a schema type expression such as `*const ManjaString`.
    pub fn parse(text: &str) -> Result<Self, GeneratorError> {
        let text = text.trim();
        if let Some(rest) = text.strip_prefix("*const ") {
            return Ok(Self::Pointer {
                mutable: false,
                target: Box::new(Self::parse(rest)?),
            });
        }
        if let Some(rest) = text.strip_prefix("*mut ") {
            return Ok(Self::Pointer {
                mutable: true,
                target: Box::new(Self::parse(rest)?),
            });
        }
        let scalar = match text {
            "void" => return Ok(Self::Void),
            "u8" => Scalar::U8,
            "i32" => Scalar::I32,
            "u32" => Scalar::U32,
            "u64" => Scalar::U64,
            "usize" => Scalar::Usize,
            "c_char" => Scalar::CChar,
            "c_void" => Scalar::CVoid,
            other => {
                if !Schema::is_identifier(other) {
                    return Err(GeneratorError::schema(format!("invalid ABI type `{text}`")));
                }
                return Ok(Self::Named(other.to_owned()));
            }
        };
        Ok(Self::Scalar(scalar))
    }

    /// Returns the Rust spelling for this type.
    #[must_use]
    pub fn rust_type(&self) -> String {
        match self {
            Self::Void => "()".to_owned(),
            Self::Scalar(Scalar::U8) => "u8".to_owned(),
            Self::Scalar(Scalar::I32) => "i32".to_owned(),
            Self::Scalar(Scalar::U32) => "u32".to_owned(),
            Self::Scalar(Scalar::U64) => "u64".to_owned(),
            Self::Scalar(Scalar::Usize) => "usize".to_owned(),
            Self::Scalar(Scalar::CChar) => "c_char".to_owned(),
            Self::Scalar(Scalar::CVoid) => "c_void".to_owned(),
            Self::Pointer { mutable, target } => format!(
                "*{} {}",
                if *mutable { "mut" } else { "const" },
                target.rust_type()
            ),
            Self::Named(name) => name.clone(),
        }
    }

    /// Returns the C type spelling for this type.
    #[must_use]
    pub fn c_type(&self) -> String {
        match self {
            Self::Void => "void".to_owned(),
            Self::Scalar(Scalar::U8) => "uint8_t".to_owned(),
            Self::Scalar(Scalar::I32) => "int32_t".to_owned(),
            Self::Scalar(Scalar::U32) => "uint32_t".to_owned(),
            Self::Scalar(Scalar::U64) => "uint64_t".to_owned(),
            Self::Scalar(Scalar::Usize) => "size_t".to_owned(),
            Self::Scalar(Scalar::CChar) => "char".to_owned(),
            Self::Scalar(Scalar::CVoid) => "void".to_owned(),
            Self::Pointer { mutable, target } => {
                let inner = target.c_type();
                if *mutable {
                    if inner.ends_with('*') {
                        format!("{inner}*")
                    } else {
                        format!("{inner} *")
                    }
                } else if inner.ends_with('*') {
                    format!("{inner} const *")
                } else {
                    format!("const {inner} *")
                }
            }
            Self::Named(name) => name.clone(),
        }
    }

    /// Returns a C declaration of `name` with this type.
    #[must_use]
    pub fn c_decl(&self, name: &str) -> String {
        let ty = self.c_type();
        if ty.ends_with('*') {
            format!("{ty}{name}")
        } else {
            format!("{ty} {name}")
        }
    }
}

impl Schema {
    /// Parses and validates a schema from TOML text.
    pub fn parse(source: &str) -> Result<Self, GeneratorError> {
        let schema: Self = toml::from_str(source)
            .map_err(|error| GeneratorError::schema(format!("parse failed: {error}")))?;
        schema.validate()?;
        Ok(schema)
    }

    /// Loads and validates a schema from disk.
    pub fn load(path: &Path) -> Result<Self, GeneratorError> {
        let source =
            std::fs::read_to_string(path).map_err(|error| GeneratorError::io(path, &error))?;
        Self::parse(&source)
    }

    /// Returns true when `value` is a valid C/Rust identifier.
    #[must_use]
    pub fn is_identifier(value: &str) -> bool {
        let mut chars = value.chars();
        let Some(first) = chars.next() else {
            return false;
        };
        (first == '_' || first.is_ascii_alphabetic())
            && chars.all(|ch| ch == '_' || ch.is_ascii_alphanumeric())
    }

    /// Finds a struct definition by name.
    #[must_use]
    pub fn find_struct(&self, name: &str) -> Option<&StructDef> {
        self.structs.iter().find(|item| item.name == name)
    }

    /// Finds a callback definition by name.
    #[must_use]
    pub fn find_callback(&self, name: &str) -> Option<&CallbackDef> {
        self.callbacks.iter().find(|item| item.name == name)
    }

    /// Finds an interface definition by name.
    #[must_use]
    pub fn find_interface(&self, name: &str) -> Option<&InterfaceDef> {
        self.interfaces.iter().find(|item| item.name == name)
    }

    /// Returns the callback mapping for a struct field, when present.
    #[must_use]
    pub fn find_interface_callback<'a>(
        &self,
        interface: &'a InterfaceDef,
        field: &str,
    ) -> Option<&'a InterfaceCallback> {
        interface.callbacks.iter().find(|item| item.field == field)
    }

    /// Finds a constant in a Rust constant group.
    #[must_use]
    pub fn find_constant(&self, group: &str, name: &str) -> Option<&Constant> {
        self.constants
            .iter()
            .find(|item| item.group == group && item.name == name)
    }

    /// Returns an integer constant value as i64.
    pub fn constant_int(&self, group: &str, name: &str) -> Result<i64, GeneratorError> {
        let constant = self
            .find_constant(group, name)
            .ok_or_else(|| GeneratorError::schema(format!("missing constant {group}::{name}")))?;
        match &constant.value {
            Some(ConstantValue::Int(value)) => Ok(*value),
            _ => Err(GeneratorError::schema(format!(
                "constant {group}::{name} is not an integer"
            ))),
        }
    }

    /// Returns the configured schema file path relative to a workspace root.
    #[must_use]
    pub fn relative_schema_path() -> &'static str {
        "abi/plugin.v1.toml"
    }

    /// Validates all schema sections and cross references.
    pub fn validate(&self) -> Result<(), GeneratorError> {
        if self.schema_version != 1 {
            return Err(GeneratorError::schema(format!(
                "unsupported schema_version {} (expected 1)",
                self.schema_version
            )));
        }
        if !Self::is_identifier(&self.header_guard) {
            return Err(GeneratorError::schema(format!(
                "invalid header guard `{}`",
                self.header_guard
            )));
        }
        self.validate_outputs()?;
        self.validate_constants()?;
        self.validate_status_codes()?;
        let names = self.collect_names()?;
        self.validate_aliases(&names)?;
        self.validate_callbacks(&names)?;
        self.validate_structs(&names)?;
        self.validate_required_types()?;
        self.validate_interfaces(&names)?;
        Ok(())
    }

    fn validate_outputs(&self) -> Result<(), GeneratorError> {
        let outputs = [
            ("header", &self.outputs.header),
            ("rust_lib", &self.outputs.rust_lib),
            ("rust_glue", &self.outputs.rust_glue),
            ("rust_tests", &self.outputs.rust_tests),
        ];
        let mut seen = HashSet::new();
        for (label, path) in outputs {
            if path.is_empty()
                || Path::new(path).is_absolute()
                || Path::new(path)
                    .components()
                    .any(|component| matches!(component, std::path::Component::ParentDir))
            {
                return Err(GeneratorError::schema(format!(
                    "invalid relative output path for {label}: `{path}`"
                )));
            }
            if !seen.insert(path.as_str()) {
                return Err(GeneratorError::schema(format!(
                    "duplicate output path for {label}: `{path}`"
                )));
            }
        }
        Ok(())
    }

    fn validate_constants(&self) -> Result<(), GeneratorError> {
        let mut groups = HashSet::new();
        let mut c_names = HashSet::new();
        for constant in &self.constants {
            if !Self::is_identifier(&constant.group) || !Self::is_identifier(&constant.name) {
                return Err(GeneratorError::schema(format!(
                    "invalid constant name `{}::{}`",
                    constant.group, constant.name
                )));
            }
            if constant.group != "PluginAbi" {
                return Err(GeneratorError::schema(format!(
                    "unsupported constant group `{}`",
                    constant.group
                )));
            }
            if !groups.insert((constant.group.as_str(), constant.name.as_str())) {
                return Err(GeneratorError::schema(format!(
                    "duplicate constant `{}::{}`",
                    constant.group, constant.name
                )));
            }
            match constant.kind.as_str() {
                "int" => {
                    let rust_type = constant.rust_type.as_deref().ok_or_else(|| {
                        GeneratorError::schema(format!(
                            "integer constant {}::{} is missing rust_type",
                            constant.group, constant.name
                        ))
                    })?;
                    let value = match &constant.value {
                        Some(ConstantValue::Int(value)) => *value,
                        _ => {
                            return Err(GeneratorError::schema(format!(
                                "integer constant {}::{} requires an integer value",
                                constant.group, constant.name
                            )));
                        }
                    };
                    match rust_type {
                        "u32" => {
                            if value < 0 || value > i64::from(u32::MAX) {
                                return Err(GeneratorError::schema(format!(
                                    "constant {}::{} value {value} is out of u32 range",
                                    constant.group, constant.name
                                )));
                            }
                        }
                        "i32" => {
                            if value < i64::from(i32::MIN) || value > i64::from(i32::MAX) {
                                return Err(GeneratorError::schema(format!(
                                    "constant {}::{} value {value} is out of i32 range",
                                    constant.group, constant.name
                                )));
                            }
                        }
                        other => {
                            return Err(GeneratorError::schema(format!(
                                "unsupported integer constant rust_type `{other}`"
                            )));
                        }
                    }
                    let c_name = self.require_c_name(constant)?;
                    if !c_names.insert(c_name.to_owned()) {
                        return Err(GeneratorError::schema(format!(
                            "duplicate C constant name `{c_name}`"
                        )));
                    }
                }
                "bytes" => {
                    let value = match &constant.value {
                        Some(ConstantValue::Str(value)) => value,
                        _ => {
                            return Err(GeneratorError::schema(format!(
                                "bytes constant {}::{} requires a string value",
                                constant.group, constant.name
                            )));
                        }
                    };
                    if value.contains('\0') {
                        return Err(GeneratorError::schema(format!(
                            "bytes constant {}::{} must not contain NUL",
                            constant.group, constant.name
                        )));
                    }
                    let c_name = self.require_c_name(constant)?;
                    if !c_names.insert(c_name.to_owned()) {
                        return Err(GeneratorError::schema(format!(
                            "duplicate C constant name `{c_name}`"
                        )));
                    }
                }
                "header_text" => {
                    if constant.value.is_some() || constant.c_name.is_some() {
                        return Err(GeneratorError::schema(format!(
                            "header_text constant {}::{} must not define value or c_name",
                            constant.group, constant.name
                        )));
                    }
                }
                other => {
                    return Err(GeneratorError::schema(format!(
                        "unknown constant kind `{other}` for {}::{}",
                        constant.group, constant.name
                    )));
                }
            }
        }
        self.require_constant("PluginAbi", "MAJOR", "int")?;
        self.require_constant("PluginAbi", "MINOR", "int")?;
        self.require_constant("PluginAbi", "GRAMMAR_ABI_VERSION", "int")?;
        self.require_constant("PluginAbi", "ENTRY_SYMBOL", "bytes")?;
        self.require_constant("PluginAbi", "HEADER", "header_text")?;
        Ok(())
    }

    fn require_constant(&self, group: &str, name: &str, kind: &str) -> Result<(), GeneratorError> {
        let Some(constant) = self.find_constant(group, name) else {
            return Err(GeneratorError::schema(format!(
                "missing required constant {group}::{name}"
            )));
        };
        if constant.kind != kind {
            return Err(GeneratorError::schema(format!(
                "constant {group}::{name} must have kind `{kind}`"
            )));
        }
        Ok(())
    }

    fn require_c_name<'a>(&self, constant: &'a Constant) -> Result<&'a str, GeneratorError> {
        let Some(c_name) = constant.c_name.as_deref() else {
            return Err(GeneratorError::schema(format!(
                "constant {}::{} is missing c_name",
                constant.group, constant.name
            )));
        };
        if !Self::is_identifier(c_name) {
            return Err(GeneratorError::schema(format!(
                "invalid C macro name `{c_name}`"
            )));
        }
        Ok(c_name)
    }

    fn validate_status_codes(&self) -> Result<(), GeneratorError> {
        if self.status_codes.is_empty() {
            return Err(GeneratorError::schema("status_codes must not be empty"));
        }
        let mut names = HashSet::new();
        let mut c_names = HashSet::new();
        for status in &self.status_codes {
            if !Self::is_identifier(&status.name) {
                return Err(GeneratorError::schema(format!(
                    "invalid status name `{}`",
                    status.name
                )));
            }
            if !Self::is_identifier(&status.c_name) {
                return Err(GeneratorError::schema(format!(
                    "invalid status C macro `{}`",
                    status.c_name
                )));
            }
            if !names.insert(status.name.as_str()) {
                return Err(GeneratorError::schema(format!(
                    "duplicate status name `{}`",
                    status.name
                )));
            }
            if !c_names.insert(status.c_name.as_str()) {
                return Err(GeneratorError::schema(format!(
                    "duplicate status C macro `{}`",
                    status.c_name
                )));
            }
        }
        Ok(())
    }

    /// Names of every declared ABI type that can be referenced by name.
    fn collect_names(&self) -> Result<NameTables<'_>, GeneratorError> {
        let mut tables = NameTables {
            structs: HashSet::new(),
            aliases: HashSet::new(),
            callbacks: HashSet::new(),
        };
        for item in &self.structs {
            if !Self::is_identifier(&item.name) {
                return Err(GeneratorError::schema(format!(
                    "invalid struct name `{}`",
                    item.name
                )));
            }
            if !tables.structs.insert(item.name.as_str()) {
                return Err(GeneratorError::schema(format!(
                    "duplicate struct `{}`",
                    item.name
                )));
            }
        }
        for item in &self.aliases {
            if !Self::is_identifier(&item.name) {
                return Err(GeneratorError::schema(format!(
                    "invalid alias name `{}`",
                    item.name
                )));
            }
            if !tables.aliases.insert(item.name.as_str()) {
                return Err(GeneratorError::schema(format!(
                    "duplicate alias `{}`",
                    item.name
                )));
            }
        }
        for item in &self.callbacks {
            if !Self::is_identifier(&item.name) {
                return Err(GeneratorError::schema(format!(
                    "invalid callback name `{}`",
                    item.name
                )));
            }
            if !tables.callbacks.insert(item.name.as_str()) {
                return Err(GeneratorError::schema(format!(
                    "duplicate callback `{}`",
                    item.name
                )));
            }
        }
        for alias in tables.aliases.iter() {
            if tables.structs.contains(alias) || tables.callbacks.contains(alias) {
                return Err(GeneratorError::schema(format!(
                    "type name `{alias}` is declared in multiple namespaces"
                )));
            }
        }
        Ok(tables)
    }

    fn validate_type(
        &self,
        text: &str,
        tables: &NameTables,
        allow_void: bool,
        allow_callback: bool,
    ) -> Result<AbiType, GeneratorError> {
        let ty = AbiType::parse(text)?;
        self.validate_parsed_type(&ty, tables, allow_void, allow_callback)?;
        Ok(ty)
    }

    fn validate_parsed_type(
        &self,
        ty: &AbiType,
        tables: &NameTables,
        allow_void: bool,
        allow_callback: bool,
    ) -> Result<(), GeneratorError> {
        match ty {
            AbiType::Void => {
                if !allow_void {
                    return Err(GeneratorError::schema("void is not valid here"));
                }
            }
            AbiType::Scalar(Scalar::CVoid | Scalar::CChar) => {}
            AbiType::Scalar(_) => {}
            AbiType::Pointer { target, .. } => {
                if matches!(target.as_ref(), AbiType::Void) {
                    return Err(GeneratorError::schema(
                        "raw void pointer must use *const/*mut c_void",
                    ));
                }
                if matches!(target.as_ref(), AbiType::Named(name) if tables.callbacks.contains(name.as_str()))
                {
                    return Err(GeneratorError::schema(
                        "function-pointer callback types must be used directly, not behind a pointer",
                    ));
                }
                self.validate_parsed_type(target, tables, false, false)?;
            }
            AbiType::Named(name) => {
                if tables.callbacks.contains(name.as_str()) {
                    if !allow_callback {
                        return Err(GeneratorError::schema(format!(
                            "callback type `{name}` is not valid here"
                        )));
                    }
                } else if !tables.structs.contains(name.as_str())
                    && !tables.aliases.contains(name.as_str())
                {
                    return Err(GeneratorError::schema(format!("unknown ABI type `{name}`")));
                }
            }
        }
        Ok(())
    }

    fn validate_aliases(&self, tables: &NameTables) -> Result<(), GeneratorError> {
        for alias in &self.aliases {
            let _ty = self.validate_type(&alias.abi_type, tables, false, false)?;
        }
        Ok(())
    }

    fn validate_callbacks(&self, tables: &NameTables) -> Result<(), GeneratorError> {
        for callback in &self.callbacks {
            if callback.name != callback.name.trim() || callback.name.is_empty() {
                return Err(GeneratorError::schema("empty callback name"));
            }
            if callback.returns != "void" {
                self.validate_type(&callback.returns, tables, false, false)?;
            }
            let mut names = HashSet::new();
            let mut saw_context = false;
            for (index, param) in callback.params.iter().enumerate() {
                if !Self::is_identifier(&param.name) {
                    return Err(GeneratorError::schema(format!(
                        "callback {} has invalid parameter name `{}`",
                        callback.name, param.name
                    )));
                }
                if !names.insert(param.name.as_str()) {
                    return Err(GeneratorError::schema(format!(
                        "callback {} has duplicate parameter `{}`",
                        callback.name, param.name
                    )));
                }
                self.validate_type(&param.abi_type, tables, false, false)?;
                if param.context {
                    if index != 0 || saw_context {
                        return Err(GeneratorError::schema(format!(
                            "callback {} context parameter must be the first and only context parameter",
                            callback.name
                        )));
                    }
                    saw_context = true;
                }
            }
        }
        Ok(())
    }

    fn validate_structs(&self, tables: &NameTables) -> Result<(), GeneratorError> {
        let allowed_derives = ["Clone", "Copy", "Debug", "Default", "Eq", "PartialEq"];
        for item in &self.structs {
            if item.fields.is_empty() {
                return Err(GeneratorError::schema(format!(
                    "struct {} must have at least one field",
                    item.name
                )));
            }
            for derive in &item.rust_derives {
                if !allowed_derives.contains(&derive.as_str()) {
                    return Err(GeneratorError::schema(format!(
                        "struct {} has unsupported derive `{derive}`",
                        item.name
                    )));
                }
            }
            for helper in &item.helpers {
                if !matches!(
                    helper.as_str(),
                    "empty" | "manja_string" | "byte_range_new" | "plugin_descriptor_new"
                ) {
                    return Err(GeneratorError::schema(format!(
                        "struct {} has unknown helper `{helper}`",
                        item.name
                    )));
                }
            }
            let mut field_names = HashSet::new();
            for field in &item.fields {
                if !Self::is_identifier(&field.name) {
                    return Err(GeneratorError::schema(format!(
                        "struct {} has invalid field name `{}`",
                        item.name, field.name
                    )));
                }
                if !field_names.insert(field.name.as_str()) {
                    return Err(GeneratorError::schema(format!(
                        "struct {} has duplicate field `{}`",
                        item.name, field.name
                    )));
                }
                self.validate_type(&field.abi_type, tables, false, true)?;
            }
            self.validate_helpers(item, &field_names)?;
        }
        Ok(())
    }

    fn validate_helpers(
        &self,
        item: &StructDef,
        field_names: &HashSet<&str>,
    ) -> Result<(), GeneratorError> {
        let has = |name: &str| field_names.contains(name);
        if item.helpers.iter().any(|helper| helper == "empty") {
            for required in ["struct_size", "abi_major", "abi_minor"] {
                if !has(required) {
                    return Err(GeneratorError::schema(format!(
                        "struct {} with empty helper is missing `{required}`",
                        item.name
                    )));
                }
            }
            for field in &item.fields {
                let ty = AbiType::parse(&field.abi_type)?;
                if matches!(ty, AbiType::Void) {
                    return Err(GeneratorError::schema(format!(
                        "struct {} field `{}` cannot be void",
                        item.name, field.name
                    )));
                }
            }
        }
        if item.helpers.iter().any(|helper| helper == "manja_string") {
            if item.name != "ManjaString" {
                return Err(GeneratorError::schema(
                    "manja_string helper is reserved for ManjaString",
                ));
            }
            if !has("data") || !has("len") {
                return Err(GeneratorError::schema(
                    "ManjaString helper requires data and len fields",
                ));
            }
        }
        if item.helpers.iter().any(|helper| helper == "byte_range_new")
            && (!has("start") || !has("end"))
        {
            return Err(GeneratorError::schema(format!(
                "struct {} byte_range_new helper requires start and end fields",
                item.name
            )));
        }
        if item
            .helpers
            .iter()
            .any(|helper| helper == "plugin_descriptor_new")
        {
            for required in ["plugin_id", "version", "activate", "deactivate"] {
                if !has(required) {
                    return Err(GeneratorError::schema(format!(
                        "struct {} plugin_descriptor_new helper is missing `{required}`",
                        item.name
                    )));
                }
            }
            if !item.helpers.iter().any(|helper| helper == "empty") {
                return Err(GeneratorError::schema(format!(
                    "struct {} plugin_descriptor_new requires empty helper",
                    item.name
                )));
            }
        }
        Ok(())
    }

    fn validate_required_types(&self) -> Result<(), GeneratorError> {
        const REQUIRED_STRUCTS: &[&str] = &[
            "ManjaString",
            "ManjaByteRange",
            "ManjaBracketPairV1",
            "ManjaLanguageDescriptorV1",
            "ManjaEditDeltaV1",
            "ManjaHighlightSpanV1",
            "ManjaHighlightSinkV1",
            "ManjaSyntaxServiceV1",
            "ManjaHostApiV1",
            "ManjaPluginDescriptorV1",
        ];
        for required in REQUIRED_STRUCTS {
            if self.find_struct(required).is_none() {
                return Err(GeneratorError::schema(format!(
                    "missing required ABI struct `{required}`"
                )));
            }
        }
        if !self
            .aliases
            .iter()
            .any(|alias| alias.name == "ManjaSyntaxSession")
        {
            return Err(GeneratorError::schema(
                "missing required alias `ManjaSyntaxSession`",
            ));
        }
        for required in ["HostHandler", "SyntaxServiceHandler"] {
            if !self
                .interfaces
                .iter()
                .any(|item| item.trait_name == required)
            {
                return Err(GeneratorError::schema(format!(
                    "missing required handler interface `{required}`"
                )));
            }
        }
        Ok(())
    }

    fn validate_interfaces(&self, tables: &NameTables) -> Result<(), GeneratorError> {
        let mut interface_names = HashSet::new();
        let mut trait_names = HashSet::new();
        let mut glue_names = HashSet::new();
        let mut covered_structs = HashSet::new();
        for interface in &self.interfaces {
            if !Self::is_identifier(&interface.name)
                || !Self::is_identifier(&interface.trait_name)
                || !Self::is_identifier(&interface.glue_name)
            {
                return Err(GeneratorError::schema(format!(
                    "invalid interface names on `{}`",
                    interface.name
                )));
            }
            if !interface_names.insert(interface.name.as_str())
                || !trait_names.insert(interface.trait_name.as_str())
                || !glue_names.insert(interface.glue_name.as_str())
            {
                return Err(GeneratorError::schema(format!(
                    "duplicate interface/trait/glue name on `{}`",
                    interface.name
                )));
            }
            let Some(struct_def) = self.find_struct(&interface.struct_name) else {
                return Err(GeneratorError::schema(format!(
                    "interface {} references unknown struct `{}`",
                    interface.name, interface.struct_name
                )));
            };
            if !covered_structs.insert(interface.struct_name.as_str()) {
                return Err(GeneratorError::schema(format!(
                    "struct `{}` has multiple interfaces",
                    interface.struct_name
                )));
            }
            for required in ["struct_size", "abi_major", "abi_minor"] {
                if struct_def.fields.iter().all(|field| field.name != required) {
                    return Err(GeneratorError::schema(format!(
                        "interface {} struct {} is missing `{required}`",
                        interface.name, interface.struct_name
                    )));
                }
            }
            let Some(context_field) = struct_def
                .fields
                .iter()
                .find(|field| field.name == interface.context_field)
            else {
                return Err(GeneratorError::schema(format!(
                    "interface {} context field `{}` is missing from {}",
                    interface.name, interface.context_field, interface.struct_name
                )));
            };
            let context_type = AbiType::parse(&context_field.abi_type)?;
            let expected_context = AbiType::Pointer {
                mutable: true,
                target: Box::new(AbiType::Scalar(Scalar::CVoid)),
            };
            if context_type != expected_context {
                return Err(GeneratorError::schema(format!(
                    "interface {} context field `{}` must be *mut c_void",
                    interface.name, interface.context_field
                )));
            }
            let mut mapped_fields = HashSet::new();
            let mut methods = HashSet::new();
            for mapping in &interface.callbacks {
                if !Self::is_identifier(&mapping.method) {
                    return Err(GeneratorError::schema(format!(
                        "interface {} has invalid method `{}`",
                        interface.name, mapping.method
                    )));
                }
                if !methods.insert(mapping.method.as_str()) {
                    return Err(GeneratorError::schema(format!(
                        "interface {} has duplicate method `{}`",
                        interface.name, mapping.method
                    )));
                }
                if !mapped_fields.insert(mapping.field.as_str()) {
                    return Err(GeneratorError::schema(format!(
                        "interface {} maps field `{}` twice",
                        interface.name, mapping.field
                    )));
                }
                let Some(field) = struct_def
                    .fields
                    .iter()
                    .find(|field| field.name == mapping.field)
                else {
                    return Err(GeneratorError::schema(format!(
                        "interface {} maps missing field `{}` on {}",
                        interface.name, mapping.field, struct_def.name
                    )));
                };
                let field_type = AbiType::parse(&field.abi_type)?;
                if field_type != AbiType::Named(mapping.callback.clone()) {
                    return Err(GeneratorError::schema(format!(
                        "interface {} field `{}` must have callback type `{}`",
                        interface.name, mapping.field, mapping.callback
                    )));
                }
                let Some(callback) = self.find_callback(&mapping.callback) else {
                    return Err(GeneratorError::schema(format!(
                        "interface {} references unknown callback `{}`",
                        interface.name, mapping.callback
                    )));
                };
                let context_params: Vec<&ParamDef> = callback
                    .params
                    .iter()
                    .filter(|param| param.context)
                    .collect();
                if context_params.len() != 1 || !callback.params[0].context {
                    return Err(GeneratorError::schema(format!(
                        "callback {} must have exactly one leading context parameter",
                        callback.name
                    )));
                }
                let is_void = callback.returns == "void";
                match mapping.panic.as_str() {
                    "ignore" if is_void => {}
                    "error" if callback.returns == "i32" => {}
                    "ignore" => {
                        return Err(GeneratorError::schema(format!(
                            "interface {} callback `{}` uses panic=ignore but returns non-void",
                            interface.name, callback.name
                        )));
                    }
                    "error" => {
                        return Err(GeneratorError::schema(format!(
                            "interface {} callback `{}` uses panic=error but does not return i32",
                            interface.name, callback.name
                        )));
                    }
                    other => {
                        return Err(GeneratorError::schema(format!(
                            "interface {} has unknown panic policy `{other}`",
                            interface.name
                        )));
                    }
                }
            }
            for field in &struct_def.fields {
                let ty = AbiType::parse(&field.abi_type)?;
                let is_callback = match &ty {
                    AbiType::Named(name) => tables.callbacks.contains(name.as_str()),
                    _ => false,
                };
                if is_callback {
                    if !mapped_fields.contains(field.name.as_str()) {
                        return Err(GeneratorError::schema(format!(
                            "interface {} does not map callback field `{}`",
                            interface.name, field.name
                        )));
                    }
                } else if !matches!(
                    field.name.as_str(),
                    "struct_size" | "abi_major" | "abi_minor"
                ) && field.name != interface.context_field
                {
                    return Err(GeneratorError::schema(format!(
                        "interface {} struct {} has unsupported field `{}`",
                        interface.name, struct_def.name, field.name
                    )));
                }
            }
            for mapping in &interface.callbacks {
                if !struct_def
                    .fields
                    .iter()
                    .any(|field| field.name == mapping.field)
                {
                    return Err(GeneratorError::schema(format!(
                        "interface {} maps field `{}` not present on {}",
                        interface.name, mapping.field, struct_def.name
                    )));
                }
            }
        }
        for required in ["ManjaHostApiV1", "ManjaSyntaxServiceV1"] {
            if !covered_structs.contains(required) {
                return Err(GeneratorError::schema(format!(
                    "missing interface for `{required}`"
                )));
            }
        }
        Ok(())
    }
}

struct NameTables<'a> {
    structs: HashSet<&'a str>,
    aliases: HashSet<&'a str>,
    callbacks: HashSet<&'a str>,
}

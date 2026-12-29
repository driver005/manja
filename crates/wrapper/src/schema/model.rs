//! Root schema document and validation.

use std::collections::HashSet;
use std::path::Path;

use serde::Deserialize;

use crate::consts::REQUIRED_STRUCTS;
use crate::error::GeneratorError;
use crate::types::{
    CallbackDef, Constant, ConstantValue, InterfaceCallback, InterfaceDef, NameTables, ParamDef,
    RustStructDef, Scalar, StatusCode, StructDef, TypeAliasDef,
};

use super::abi::AbiType;
use super::outputs::Outputs;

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
    /// Schema-driven Rust owned structs and conversion rules.
    #[serde(default)]
    pub rust_structs: Vec<RustStructDef>,
    /// Callback-to-handler interface mappings for generated glue.
    #[serde(default)]
    pub interfaces: Vec<InterfaceDef>,
}

impl Schema {
    /// Creates a schema with the required version, header guard, and output paths; optional
    /// sections start empty.
    #[must_use]
    pub fn new(schema_version: u32, header_guard: impl Into<String>, outputs: Outputs) -> Self {
        Self {
            schema_version,
            header_guard: header_guard.into(),
            outputs,
            constants: Vec::new(),
            status_codes: Vec::new(),
            aliases: Vec::new(),
            callbacks: Vec::new(),
            structs: Vec::new(),
            rust_structs: Vec::new(),
            interfaces: Vec::new(),
        }
    }

    /// Consumes the schema; it is a pure value with no external resources.
    pub fn destroy(self) {}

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

    /// Finds a schema-driven Rust owned-struct definition by name.
    #[must_use]
    pub fn find_rust_struct(&self, name: &str) -> Option<&RustStructDef> {
        self.rust_structs.iter().find(|item| item.name == name)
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
        self.validate_rust_structs(&names)?;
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
        let mut tables = NameTables::new();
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

    fn validate_rust_structs(&self, tables: &NameTables) -> Result<(), GeneratorError> {
        let allowed_derives = ["Clone", "Copy", "Debug", "Default", "Eq", "PartialEq"];
        let allowed_kinds = ["string", "strings", "structs", "copy"];
        let allowed_validate = [
            "plugin_id",
            "semver",
            "non_empty",
            "extensions",
            "non_empty_items",
            "non_empty_pairs",
            "range",
        ];
        let allowed_require = ["callback", "grammar"];
        let mut rust_names = HashSet::new();
        for item in &self.rust_structs {
            if !Self::is_identifier(&item.name) {
                return Err(GeneratorError::schema(format!(
                    "invalid rust struct name `{}`",
                    item.name
                )));
            }
            if !rust_names.insert(item.name.as_str()) {
                return Err(GeneratorError::schema(format!(
                    "duplicate rust struct `{}`",
                    item.name
                )));
            }
            if tables.structs.contains(item.name.as_str())
                || tables.aliases.contains(item.name.as_str())
                || tables.callbacks.contains(item.name.as_str())
                || matches!(item.name.as_str(), "PluginAbi" | "ManjaStatus" | "AbiError")
            {
                return Err(GeneratorError::schema(format!(
                    "rust struct `{}` conflicts with an existing type name",
                    item.name
                )));
            }
        }
        for item in &self.rust_structs {
            if item.target.trim().is_empty() {
                return Err(GeneratorError::schema(format!(
                    "rust struct {} is missing a target label",
                    item.name
                )));
            }
            if let Some(raw_field) = &item.raw_field {
                if !Self::is_identifier(raw_field) {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} has invalid raw_field `{raw_field}`",
                        item.name
                    )));
                }
                if !item.header {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} raw_field requires a header source",
                        item.name
                    )));
                }
            }
            let Some(source_def) = self.find_struct(&item.source) else {
                return Err(GeneratorError::schema(format!(
                    "rust struct {} references unknown source struct `{}`",
                    item.name, item.source
                )));
            };
            if item.header {
                for required in ["struct_size", "abi_major", "abi_minor"] {
                    if source_def.fields.iter().all(|field| field.name != required) {
                        return Err(GeneratorError::schema(format!(
                            "rust struct {} header source {} is missing `{required}`",
                            item.name, item.source
                        )));
                    }
                }
            }
            if item.fields.is_empty() {
                return Err(GeneratorError::schema(format!(
                    "rust struct {} must have at least one field",
                    item.name
                )));
            }
            let mut seen_derives = HashSet::new();
            for derive in &item.derives {
                if !allowed_derives.contains(&derive.as_str()) {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} has unsupported derive `{derive}`",
                        item.name
                    )));
                }
                if !seen_derives.insert(derive.as_str()) {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} has duplicate derive `{derive}`",
                        item.name
                    )));
                }
            }
            let mut field_names = HashSet::new();
            for field in &item.fields {
                if !Self::is_identifier(&field.name) {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} has invalid field name `{}`",
                        item.name, field.name
                    )));
                }
                if !field_names.insert(field.name.as_str()) {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} has duplicate field `{}`",
                        item.name, field.name
                    )));
                }
                if item.raw_field.as_deref() == Some(field.name.as_str()) {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} field `{}` conflicts with raw_field",
                        item.name, field.name
                    )));
                }
                if !allowed_kinds.contains(&field.kind.as_str()) {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} field `{}` has unknown kind `{}`",
                        item.name, field.name, field.kind
                    )));
                }
                let Some(source_field) = source_def
                    .fields
                    .iter()
                    .find(|source_field| source_field.name == field.from)
                else {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} field `{}` references missing source field `{}`",
                        item.name, field.name, field.from
                    )));
                };
                let source_type = AbiType::parse(&source_field.abi_type)?;
                match field.kind.as_str() {
                    "string" => {
                        if !matches!(&source_type, AbiType::Named(name) if name == "ManjaString") {
                            return Err(GeneratorError::schema(format!(
                                "rust struct {} field `{}` kind string requires ManjaString source",
                                item.name, field.name
                            )));
                        }
                        if field.count.is_some() || field.item.is_some() {
                            return Err(GeneratorError::schema(format!(
                                "rust struct {} field `{}` kind string must not define count or item",
                                item.name, field.name
                            )));
                        }
                    }
                    "strings" => {
                        if !matches!(
                            &source_type,
                            AbiType::Pointer { mutable: false, target }
                                if matches!(target.as_ref(), AbiType::Named(name) if name == "ManjaString")
                        ) {
                            return Err(GeneratorError::schema(format!(
                                "rust struct {} field `{}` kind strings requires *const ManjaString source",
                                item.name, field.name
                            )));
                        }
                        if field.item.is_some() {
                            return Err(GeneratorError::schema(format!(
                                "rust struct {} field `{}` kind strings must not define item",
                                item.name, field.name
                            )));
                        }
                        let Some(count) = field.count.as_deref() else {
                            return Err(GeneratorError::schema(format!(
                                "rust struct {} field `{}` kind strings requires count",
                                item.name, field.name
                            )));
                        };
                        self.validate_rust_count_field(
                            source_def,
                            item,
                            field.name.as_str(),
                            count,
                        )?;
                    }
                    "structs" => {
                        let Some(count) = field.count.as_deref() else {
                            return Err(GeneratorError::schema(format!(
                                "rust struct {} field `{}` kind structs requires count",
                                item.name, field.name
                            )));
                        };
                        self.validate_rust_count_field(
                            source_def,
                            item,
                            field.name.as_str(),
                            count,
                        )?;
                        let Some(item_name) = field.item.as_deref() else {
                            return Err(GeneratorError::schema(format!(
                                "rust struct {} field `{}` kind structs requires item",
                                item.name, field.name
                            )));
                        };
                        if !rust_names.contains(item_name) {
                            return Err(GeneratorError::schema(format!(
                                "rust struct {} field `{}` references unknown rust struct `{item_name}`",
                                item.name, field.name
                            )));
                        }
                        let item_def = self
                            .find_rust_struct(item_name)
                            .ok_or_else(|| GeneratorError::schema("missing rust struct"))?;
                        if !matches!(
                            &source_type,
                            AbiType::Pointer { mutable: false, target }
                                if matches!(target.as_ref(), AbiType::Named(name) if name == &item_def.source)
                        ) {
                            return Err(GeneratorError::schema(format!(
                                "rust struct {} field `{}` must be *const {} to match item {item_name}",
                                item.name, field.name, item_def.source
                            )));
                        }
                    }
                    "copy" => {
                        if field.count.is_some() || field.item.is_some() {
                            return Err(GeneratorError::schema(format!(
                                "rust struct {} field `{}` kind copy must not define count or item",
                                item.name, field.name
                            )));
                        }
                        let copyable = match &source_type {
                            AbiType::Scalar(_) | AbiType::Pointer { .. } => true,
                            AbiType::Named(name) => tables.callbacks.contains(name.as_str()),
                            _ => false,
                        };
                        if !copyable {
                            return Err(GeneratorError::schema(format!(
                                "rust struct {} field `{}` kind copy requires a scalar, pointer, or callback source",
                                item.name, field.name
                            )));
                        }
                    }
                    _ => {}
                }
            }
            if let Some(context) = &item.context_field {
                if !Self::is_identifier(context) {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} has invalid context_field `{context}`",
                        item.name
                    )));
                }
                let Some(first) = item.fields.first() else {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} context_field `{context}` must be the first field",
                        item.name
                    )));
                };
                if first.name != *context {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} context_field `{context}` must be the first field",
                        item.name
                    )));
                }
                if first.kind != "string" {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} context_field `{context}` must be a string field",
                        item.name
                    )));
                }
            }
            for rule in &item.validate {
                let Some(field) = item.fields.iter().find(|field| field.name == rule.field) else {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} validate references missing field `{}`",
                        item.name, rule.field
                    )));
                };
                if !allowed_validate.contains(&rule.rule.as_str()) {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} has unknown validation rule `{}`",
                        item.name, rule.rule
                    )));
                }
                if let Some(error_field) = &rule.error_field
                    && !Self::is_identifier(error_field)
                {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} validate field `{}` has invalid error_field `{error_field}`",
                        item.name, rule.field
                    )));
                }
                if let Some(message) = &rule.message
                    && message.is_empty()
                {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} validate field `{}` has empty message",
                        item.name, rule.field
                    )));
                }
                if let Some(status) = &rule.status
                    && !self.status_codes.iter().any(|code| code.name == *status)
                {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} validate field `{}` references unknown status `{status}`",
                        item.name, rule.field
                    )));
                }
                match rule.rule.as_str() {
                    "plugin_id" | "semver" | "non_empty" if field.kind != "string" => {
                        return Err(GeneratorError::schema(format!(
                            "rust struct {} validation rule `{}` on `{}` requires kind string",
                            item.name, rule.rule, rule.field
                        )));
                    }
                    "extensions" | "non_empty_items" if field.kind != "strings" => {
                        return Err(GeneratorError::schema(format!(
                            "rust struct {} validation rule `{}` on `{}` requires kind strings",
                            item.name, rule.rule, rule.field
                        )));
                    }
                    "non_empty_pairs" if field.kind != "structs" => {
                        return Err(GeneratorError::schema(format!(
                            "rust struct {} validation rule `{}` on `{}` requires kind structs",
                            item.name, rule.rule, rule.field
                        )));
                    }
                    "range" => {
                        let Some(min) = rule.min else {
                            return Err(GeneratorError::schema(format!(
                                "rust struct {} range validation on `{}` requires min",
                                item.name, rule.field
                            )));
                        };
                        let Some(max) = rule.max else {
                            return Err(GeneratorError::schema(format!(
                                "rust struct {} range validation on `{}` requires max",
                                item.name, rule.field
                            )));
                        };
                        if min > max {
                            return Err(GeneratorError::schema(format!(
                                "rust struct {} range validation on `{}` has min greater than max",
                                item.name, rule.field
                            )));
                        }
                    }
                    _ => {}
                }
                if rule.rule != "range" && (rule.min.is_some() || rule.max.is_some()) {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} validation rule `{}` on `{}` may only use min/max with range",
                        item.name, rule.rule, rule.field
                    )));
                }
            }
            for rule in &item.require {
                if !allowed_require.contains(&rule.rule.as_str()) {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} has unknown require rule `{}`",
                        item.name, rule.rule
                    )));
                }
                if !Self::is_identifier(&rule.field) {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} require has invalid field `{}`",
                        item.name, rule.field
                    )));
                }
                if let Some(message) = &rule.message
                    && message.is_empty()
                {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} require field `{}` has empty message",
                        item.name, rule.field
                    )));
                }
                let owned = item.fields.iter().find(|field| field.name == rule.field);
                let source_field = source_def
                    .fields
                    .iter()
                    .find(|field| field.name == rule.field);
                match owned {
                    Some(field) => {
                        if field.kind != "copy" {
                            return Err(GeneratorError::schema(format!(
                                "rust struct {} require field `{}` must be kind copy",
                                item.name, rule.field
                            )));
                        }
                        let source_field = source_def
                            .fields
                            .iter()
                            .find(|source_field| source_field.name == field.from)
                            .ok_or_else(|| {
                                GeneratorError::schema(format!(
                                    "rust struct {} require field `{}` is missing its source",
                                    item.name, rule.field
                                ))
                            })?;
                        let source_type = AbiType::parse(&source_field.abi_type)?;
                        if !matches!(&source_type, AbiType::Named(name) if tables.callbacks.contains(name.as_str()))
                        {
                            return Err(GeneratorError::schema(format!(
                                "rust struct {} require field `{}` must reference a callback",
                                item.name, rule.field
                            )));
                        }
                    }
                    None => {
                        if item.raw_field.is_none() {
                            return Err(GeneratorError::schema(format!(
                                "rust struct {} require references missing owned field `{}`",
                                item.name, rule.field
                            )));
                        }
                        let Some(source_field) = source_field else {
                            return Err(GeneratorError::schema(format!(
                                "rust struct {} require references missing field `{}`",
                                item.name, rule.field
                            )));
                        };
                        let source_type = AbiType::parse(&source_field.abi_type)?;
                        if !matches!(&source_type, AbiType::Named(name) if tables.callbacks.contains(name.as_str()))
                        {
                            return Err(GeneratorError::schema(format!(
                                "rust struct {} require field `{}` must reference a callback",
                                item.name, rule.field
                            )));
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn validate_rust_count_field(
        &self,
        source_def: &StructDef,
        item: &RustStructDef,
        field: &str,
        count: &str,
    ) -> Result<(), GeneratorError> {
        let Some(count_field) = source_def
            .fields
            .iter()
            .find(|source_field| source_field.name == count)
        else {
            return Err(GeneratorError::schema(format!(
                "rust struct {} field `{field}` references missing count field `{count}`",
                item.name
            )));
        };
        let count_type = AbiType::parse(&count_field.abi_type)?;
        if count_type != AbiType::Scalar(Scalar::Usize) {
            return Err(GeneratorError::schema(format!(
                "rust struct {} field `{field}` count `{count}` must be usize",
                item.name
            )));
        }
        Ok(())
    }

    fn validate_required_types(&self) -> Result<(), GeneratorError> {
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
        for required in [
            "HostHandler",
            "SyntaxServiceHandler",
            "DocumentServiceHandler",
        ] {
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
        for required in [
            "ManjaHostApiV1",
            "ManjaSyntaxServiceV1",
            "ManjaDocumentServiceV1",
        ] {
            if !covered_structs.contains(required) {
                return Err(GeneratorError::schema(format!(
                    "missing interface for `{required}`"
                )));
            }
        }
        Ok(())
    }
}

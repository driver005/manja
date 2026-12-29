//! Root schema document and validation orchestration.

use std::collections::HashSet;
use std::path::Path;

use serde::Deserialize;

use crate::consts::REQUIRED_STRUCTS;
use crate::error::GeneratorError;
use crate::types::{
    CallbackDef, Constant, ConstantValue, InterfaceCallback, InterfaceDef, NameTables,
    RustStructDef, StatusCode, StructDef, TypeAliasDef,
};

use super::outputs::Outputs;
use super::resolver::Resolver;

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
        self.outputs.validate()?;
        self.validate_constants()?;
        self.validate_status_codes()?;
        let names = self.collect_names()?;
        let resolver = Resolver::new(self, &names);
        for alias in &self.aliases {
            alias.validate_against(&resolver)?;
        }
        for callback in &self.callbacks {
            callback.validate_against(&resolver)?;
        }
        for item in &self.structs {
            item.validate_against(&resolver)?;
        }
        self.validate_rust_structs(&resolver)?;
        self.validate_required_types()?;
        self.validate_interfaces(&resolver)?;
        Ok(())
    }

    fn validate_constants(&self) -> Result<(), GeneratorError> {
        let mut groups = HashSet::new();
        let mut c_names = HashSet::new();
        for constant in &self.constants {
            constant.validate()?;
            if !groups.insert((constant.group.as_str(), constant.name.as_str())) {
                return Err(GeneratorError::schema(format!(
                    "duplicate constant `{}::{}`",
                    constant.group, constant.name
                )));
            }
            if let Some(c_name) = constant.validate_against()?
                && !c_names.insert(c_name.to_owned())
            {
                return Err(GeneratorError::schema(format!(
                    "duplicate C constant name `{c_name}`"
                )));
            }
        }
        for (name, kind) in [
            ("MAJOR", "int"),
            ("MINOR", "int"),
            ("GRAMMAR_ABI_VERSION", "int"),
            ("ENTRY_SYMBOL", "bytes"),
            ("HEADER", "header_text"),
        ] {
            let Some(constant) = self.find_constant("PluginAbi", name) else {
                return Err(GeneratorError::schema(format!(
                    "missing required constant PluginAbi::{name}"
                )));
            };
            if constant.kind != kind {
                return Err(GeneratorError::schema(format!(
                    "constant PluginAbi::{name} must have kind `{kind}`"
                )));
            }
        }
        Ok(())
    }

    fn validate_status_codes(&self) -> Result<(), GeneratorError> {
        if self.status_codes.is_empty() {
            return Err(GeneratorError::schema("status_codes must not be empty"));
        }
        let mut names = HashSet::new();
        let mut c_names = HashSet::new();
        for status in &self.status_codes {
            status.validate()?;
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

    /// Collects every declared ABI type name and checks namespace uniqueness.
    fn collect_names(&self) -> Result<NameTables<'_>, GeneratorError> {
        let mut tables = NameTables::new();
        for item in &self.structs {
            item.validate()?;
            if !tables.structs.insert(item.name.as_str()) {
                return Err(GeneratorError::schema(format!(
                    "duplicate struct `{}`",
                    item.name
                )));
            }
        }
        for item in &self.aliases {
            item.validate()?;
            if !tables.aliases.insert(item.name.as_str()) {
                return Err(GeneratorError::schema(format!(
                    "duplicate alias `{}`",
                    item.name
                )));
            }
        }
        for item in &self.callbacks {
            item.validate()?;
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

    fn validate_rust_structs(&self, resolver: &Resolver<'_, '_>) -> Result<(), GeneratorError> {
        let mut rust_names = HashSet::new();
        for item in &self.rust_structs {
            item.validate()?;
            item.validate_name(resolver, &mut rust_names)?;
        }
        for item in &self.rust_structs {
            item.validate_against(resolver, &rust_names)?;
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
            .any(|alias| alias.name == "ManjaSession")
        {
            return Err(GeneratorError::schema(
                "missing required alias `ManjaSession`",
            ));
        }
        for required in [
            "HostHandler",
            "SyntaxServiceHandler",
            "DocumentServiceHandler",
            "LanguageServiceHandler",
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

    fn validate_interfaces<'s>(
        &'s self,
        resolver: &Resolver<'s, '_>,
    ) -> Result<(), GeneratorError> {
        let mut interface_names = HashSet::new();
        let mut trait_names = HashSet::new();
        let mut glue_names = HashSet::new();
        let mut covered_structs = HashSet::new();
        let mut generated_type_names: HashSet<&str> = HashSet::new();
        for name in resolver
            .tables()
            .structs
            .iter()
            .chain(resolver.tables().aliases.iter())
            .chain(resolver.tables().callbacks.iter())
        {
            generated_type_names.insert(name);
        }
        for item in &self.rust_structs {
            generated_type_names.insert(item.name.as_str());
        }
        for reserved in ["PluginAbi", "ManjaStatus", "AbiError", "ServiceVtable"] {
            generated_type_names.insert(reserved);
        }
        for interface in &self.interfaces {
            interface.validate()?;
            if !interface_names.insert(interface.name.as_str())
                || !trait_names.insert(interface.trait_name.as_str())
                || !glue_names.insert(interface.glue_name.as_str())
            {
                return Err(GeneratorError::schema(format!(
                    "duplicate interface/trait/glue name on `{}`",
                    interface.name
                )));
            }
            interface.validate_enums(&mut generated_type_names)?;
            if !covered_structs.insert(interface.struct_name.as_str()) {
                return Err(GeneratorError::schema(format!(
                    "struct `{}` has multiple interfaces",
                    interface.struct_name
                )));
            }
            interface.validate_against(self, resolver)?;
        }
        for required in [
            "ManjaHostApiV1",
            "ManjaSyntaxServiceV1",
            "ManjaDocumentServiceV1",
            "ManjaLanguageServiceV1",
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

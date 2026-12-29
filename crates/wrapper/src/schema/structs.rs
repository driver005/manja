//! C ABI struct schema validation.

use std::collections::HashSet;

use crate::error::GeneratorError;
use crate::types::StructDef;

use super::abi::AbiType;
use super::resolver::Resolver;

impl StructDef {
    /// Validates field names, types, derives, helpers, and helper field coverage.
    pub(crate) fn validate_against(
        &self,
        resolver: &Resolver<'_, '_>,
    ) -> Result<(), GeneratorError> {
        let allowed_derives = ["Clone", "Copy", "Debug", "Default", "Eq", "PartialEq"];
        if self.fields.is_empty() {
            return Err(GeneratorError::schema(format!(
                "struct {} must have at least one field",
                self.name
            )));
        }
        for derive in &self.rust_derives {
            if !allowed_derives.contains(&derive.as_str()) {
                return Err(GeneratorError::schema(format!(
                    "struct {} has unsupported derive `{derive}`",
                    self.name
                )));
            }
        }
        for helper in &self.helpers {
            if !matches!(
                helper.as_str(),
                "empty" | "manja_string" | "byte_range_new" | "plugin_descriptor_new"
            ) {
                return Err(GeneratorError::schema(format!(
                    "struct {} has unknown helper `{helper}`",
                    self.name
                )));
            }
        }
        let mut field_names = HashSet::new();
        for field in &self.fields {
            if !field_names.insert(field.name.as_str()) {
                return Err(GeneratorError::schema(format!(
                    "struct {} has duplicate field `{}`",
                    self.name, field.name
                )));
            }
            resolver.validate_type(&field.abi_type, false, true)?;
        }
        self.validate_helpers(&field_names)
    }

    fn validate_helpers(&self, field_names: &HashSet<&str>) -> Result<(), GeneratorError> {
        let has = |name: &str| field_names.contains(name);
        if self.helpers.iter().any(|helper| helper == "empty") {
            for required in ["struct_size", "abi_major", "abi_minor"] {
                if !has(required) {
                    return Err(GeneratorError::schema(format!(
                        "struct {} with empty helper is missing `{required}`",
                        self.name
                    )));
                }
            }
            for field in &self.fields {
                let ty = AbiType::parse(&field.abi_type)?;
                if matches!(ty, AbiType::Void) {
                    return Err(GeneratorError::schema(format!(
                        "struct {} field `{}` cannot be void",
                        self.name, field.name
                    )));
                }
            }
        }
        if self.helpers.iter().any(|helper| helper == "manja_string") {
            if self.name != "ManjaString" {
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
        if self.helpers.iter().any(|helper| helper == "byte_range_new")
            && (!has("start") || !has("end"))
        {
            return Err(GeneratorError::schema(format!(
                "struct {} byte_range_new helper requires start and end fields",
                self.name
            )));
        }
        if self
            .helpers
            .iter()
            .any(|helper| helper == "plugin_descriptor_new")
        {
            for required in ["plugin_id", "version", "activate", "deactivate"] {
                if !has(required) {
                    return Err(GeneratorError::schema(format!(
                        "struct {} plugin_descriptor_new helper is missing `{required}`",
                        self.name
                    )));
                }
            }
            if !self.helpers.iter().any(|helper| helper == "empty") {
                return Err(GeneratorError::schema(format!(
                    "struct {} plugin_descriptor_new requires empty helper",
                    self.name
                )));
            }
        }
        Ok(())
    }
}

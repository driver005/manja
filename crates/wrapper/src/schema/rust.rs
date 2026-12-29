//! Schema-driven Rust owned-struct validation.

use std::collections::HashSet;

use crate::error::GeneratorError;
use crate::types::{
    RustFieldDef, RustRequireDef, RustStructDef, RustValidateDef, Scalar, StructDef,
};

use super::abi::AbiType;
use super::resolver::Resolver;

impl RustStructDef {
    /// Validates the unique owned name and checks for conflicts with declared types.
    pub(crate) fn validate_name<'a>(
        &'a self,
        resolver: &Resolver<'_, '_>,
        rust_names: &mut HashSet<&'a str>,
    ) -> Result<(), GeneratorError> {
        if !rust_names.insert(self.name.as_str()) {
            return Err(GeneratorError::schema(format!(
                "duplicate rust struct `{}`",
                self.name
            )));
        }
        let tables = resolver.tables();
        if tables.structs.contains(self.name.as_str())
            || tables.aliases.contains(self.name.as_str())
            || tables.callbacks.contains(self.name.as_str())
            || matches!(self.name.as_str(), "PluginAbi" | "ManjaStatus" | "AbiError")
        {
            return Err(GeneratorError::schema(format!(
                "rust struct `{}` conflicts with an existing type name",
                self.name
            )));
        }
        Ok(())
    }

    /// Validates conversion metadata, fields, and validation/require rules.
    pub(crate) fn validate_against(
        &self,
        resolver: &Resolver<'_, '_>,
        rust_names: &HashSet<&str>,
    ) -> Result<(), GeneratorError> {
        let allowed_derives = ["Clone", "Copy", "Debug", "Default", "Eq", "PartialEq"];
        if self.target.trim().is_empty() {
            return Err(GeneratorError::schema(format!(
                "rust struct {} is missing a target label",
                self.name
            )));
        }
        if self.raw_field.is_some() && !self.header {
            return Err(GeneratorError::schema(format!(
                "rust struct {} raw_field requires a header source",
                self.name
            )));
        }
        let Some(source_def) = resolver.schema().find_struct(&self.source) else {
            return Err(GeneratorError::schema(format!(
                "rust struct {} references unknown source struct `{}`",
                self.name, self.source
            )));
        };
        if self.header {
            for required in ["struct_size", "abi_major", "abi_minor"] {
                if source_def.fields.iter().all(|field| field.name != required) {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} header source {} is missing `{required}`",
                        self.name, self.source
                    )));
                }
            }
        }
        if self.fields.is_empty() {
            return Err(GeneratorError::schema(format!(
                "rust struct {} must have at least one field",
                self.name
            )));
        }
        let mut seen_derives = HashSet::new();
        for derive in &self.derives {
            if !allowed_derives.contains(&derive.as_str()) {
                return Err(GeneratorError::schema(format!(
                    "rust struct {} has unsupported derive `{derive}`",
                    self.name
                )));
            }
            if !seen_derives.insert(derive.as_str()) {
                return Err(GeneratorError::schema(format!(
                    "rust struct {} has duplicate derive `{derive}`",
                    self.name
                )));
            }
        }
        let mut field_names = HashSet::new();
        for field in &self.fields {
            if !field_names.insert(field.name.as_str()) {
                return Err(GeneratorError::schema(format!(
                    "rust struct {} has duplicate field `{}`",
                    self.name, field.name
                )));
            }
            if self.raw_field.as_deref() == Some(field.name.as_str()) {
                return Err(GeneratorError::schema(format!(
                    "rust struct {} field `{}` conflicts with raw_field",
                    self.name, field.name
                )));
            }
            field.validate_against(self, source_def, resolver, rust_names)?;
        }
        if let Some(context) = &self.context_field {
            let Some(first) = self.fields.first() else {
                return Err(GeneratorError::schema(format!(
                    "rust struct {} context_field `{context}` must be the first field",
                    self.name
                )));
            };
            if first.name != *context {
                return Err(GeneratorError::schema(format!(
                    "rust struct {} context_field `{context}` must be the first field",
                    self.name
                )));
            }
            if first.kind != "string" {
                return Err(GeneratorError::schema(format!(
                    "rust struct {} context_field `{context}` must be a string field",
                    self.name
                )));
            }
        }
        for rule in &self.validate {
            rule.validate_against(self, resolver)?;
        }
        for rule in &self.require {
            rule.validate_against(self, source_def, resolver)?;
        }
        Ok(())
    }
}

impl RustFieldDef {
    /// Validates one copied field conversion against its source ABI field.
    pub(crate) fn validate_against(
        &self,
        owner: &RustStructDef,
        source_def: &StructDef,
        resolver: &Resolver<'_, '_>,
        rust_names: &HashSet<&str>,
    ) -> Result<(), GeneratorError> {
        let Some(source_field) = source_def
            .fields
            .iter()
            .find(|source_field| source_field.name == self.from)
        else {
            return Err(GeneratorError::schema(format!(
                "rust struct {} field `{}` references missing source field `{}`",
                owner.name, self.name, self.from
            )));
        };
        let source_type = AbiType::parse(&source_field.abi_type)?;
        match self.kind.as_str() {
            "string" => {
                if !matches!(&source_type, AbiType::Named(name) if name == "ManjaString") {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} field `{}` kind string requires ManjaString source",
                        owner.name, self.name
                    )));
                }
                if self.count.is_some() || self.item.is_some() {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} field `{}` kind string must not define count or item",
                        owner.name, self.name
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
                        owner.name, self.name
                    )));
                }
                if self.item.is_some() {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} field `{}` kind strings must not define item",
                        owner.name, self.name
                    )));
                }
                let Some(count) = self.count.as_deref() else {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} field `{}` kind strings requires count",
                        owner.name, self.name
                    )));
                };
                self.validate_count(owner, source_def, count)?;
            }
            "structs" => {
                let Some(count) = self.count.as_deref() else {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} field `{}` kind structs requires count",
                        owner.name, self.name
                    )));
                };
                self.validate_count(owner, source_def, count)?;
                let Some(item_name) = self.item.as_deref() else {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} field `{}` kind structs requires item",
                        owner.name, self.name
                    )));
                };
                if !rust_names.contains(item_name) {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} field `{}` references unknown rust struct `{item_name}`",
                        owner.name, self.name
                    )));
                }
                let item_def = resolver
                    .schema()
                    .find_rust_struct(item_name)
                    .ok_or_else(|| GeneratorError::schema("missing rust struct"))?;
                if !matches!(
                    &source_type,
                    AbiType::Pointer { mutable: false, target }
                        if matches!(target.as_ref(), AbiType::Named(name) if name == &item_def.source)
                ) {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} field `{}` must be *const {} to match item {item_name}",
                        owner.name, self.name, item_def.source
                    )));
                }
            }
            "copy" => {
                if self.count.is_some() || self.item.is_some() {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} field `{}` kind copy must not define count or item",
                        owner.name, self.name
                    )));
                }
                let copyable = match &source_type {
                    AbiType::Scalar(_) | AbiType::Pointer { .. } => true,
                    AbiType::Named(name) => resolver.tables().callbacks.contains(name.as_str()),
                    _ => false,
                };
                if !copyable {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} field `{}` kind copy requires a scalar, pointer, or callback source",
                        owner.name, self.name
                    )));
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn validate_count(
        &self,
        owner: &RustStructDef,
        source_def: &StructDef,
        count: &str,
    ) -> Result<(), GeneratorError> {
        let Some(count_field) = source_def
            .fields
            .iter()
            .find(|source_field| source_field.name == count)
        else {
            return Err(GeneratorError::schema(format!(
                "rust struct {} field `{}` references missing count field `{count}`",
                owner.name, self.name
            )));
        };
        let count_type = AbiType::parse(&count_field.abi_type)?;
        if count_type != AbiType::Scalar(Scalar::Usize) {
            return Err(GeneratorError::schema(format!(
                "rust struct {} field `{}` count `{count}` must be usize",
                owner.name, self.name
            )));
        }
        Ok(())
    }
}

impl RustValidateDef {
    /// Validates one field validation rule against its owning field and status table.
    pub(crate) fn validate_against(
        &self,
        owner: &RustStructDef,
        resolver: &Resolver<'_, '_>,
    ) -> Result<(), GeneratorError> {
        let Some(field) = owner.fields.iter().find(|field| field.name == self.field) else {
            return Err(GeneratorError::schema(format!(
                "rust struct {} validate references missing field `{}`",
                owner.name, self.field
            )));
        };
        if let Some(status) = &self.status
            && !resolver
                .schema()
                .status_codes
                .iter()
                .any(|code| code.name == *status)
        {
            return Err(GeneratorError::schema(format!(
                "rust struct {} validate field `{}` references unknown status `{status}`",
                owner.name, self.field
            )));
        }
        match self.rule.as_str() {
            "plugin_id" | "semver" | "non_empty" if field.kind != "string" => {
                return Err(GeneratorError::schema(format!(
                    "rust struct {} validation rule `{}` on `{}` requires kind string",
                    owner.name, self.rule, self.field
                )));
            }
            "extensions" | "non_empty_items" if field.kind != "strings" => {
                return Err(GeneratorError::schema(format!(
                    "rust struct {} validation rule `{}` on `{}` requires kind strings",
                    owner.name, self.rule, self.field
                )));
            }
            "non_empty_pairs" if field.kind != "structs" => {
                return Err(GeneratorError::schema(format!(
                    "rust struct {} validation rule `{}` on `{}` requires kind structs",
                    owner.name, self.rule, self.field
                )));
            }
            "range" => {
                let Some(min) = self.min else {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} range validation on `{}` requires min",
                        owner.name, self.field
                    )));
                };
                let Some(max) = self.max else {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} range validation on `{}` requires max",
                        owner.name, self.field
                    )));
                };
                if min > max {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} range validation on `{}` has min greater than max",
                        owner.name, self.field
                    )));
                }
            }
            _ => {}
        }
        if self.rule != "range" && (self.min.is_some() || self.max.is_some()) {
            return Err(GeneratorError::schema(format!(
                "rust struct {} validation rule `{}` on `{}` may only use min/max with range",
                owner.name, self.rule, self.field
            )));
        }
        Ok(())
    }
}

impl RustRequireDef {
    /// Validates one required-callback rule against owned and source fields.
    pub(crate) fn validate_against(
        &self,
        owner: &RustStructDef,
        source_def: &StructDef,
        resolver: &Resolver<'_, '_>,
    ) -> Result<(), GeneratorError> {
        let owned = owner.fields.iter().find(|field| field.name == self.field);
        let source_field = source_def
            .fields
            .iter()
            .find(|field| field.name == self.field);
        match owned {
            Some(field) => {
                if field.kind != "copy" {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} require field `{}` must be kind copy",
                        owner.name, self.field
                    )));
                }
                let source_field = source_def
                    .fields
                    .iter()
                    .find(|source_field| source_field.name == field.from)
                    .ok_or_else(|| {
                        GeneratorError::schema(format!(
                            "rust struct {} require field `{}` is missing its source",
                            owner.name, self.field
                        ))
                    })?;
                let source_type = AbiType::parse(&source_field.abi_type)?;
                if !matches!(&source_type, AbiType::Named(name) if resolver.tables().callbacks.contains(name.as_str()))
                {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} require field `{}` must reference a callback",
                        owner.name, self.field
                    )));
                }
            }
            None => {
                if owner.raw_field.is_none() {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} require references missing owned field `{}`",
                        owner.name, self.field
                    )));
                }
                let Some(source_field) = source_field else {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} require references missing field `{}`",
                        owner.name, self.field
                    )));
                };
                let source_type = AbiType::parse(&source_field.abi_type)?;
                if !matches!(&source_type, AbiType::Named(name) if resolver.tables().callbacks.contains(name.as_str()))
                {
                    return Err(GeneratorError::schema(format!(
                        "rust struct {} require field `{}` must reference a callback",
                        owner.name, self.field
                    )));
                }
            }
        }
        Ok(())
    }
}

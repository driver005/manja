//! Handler/glue interface schema validation.

use std::collections::{HashMap, HashSet};

use crate::error::GeneratorError;
use crate::types::{InterfaceDef, ParamDef, Scalar};

use super::abi::AbiType;
use super::model::Schema;
use super::resolver::Resolver;

impl InterfaceDef {
    /// Validates optional call/reply enum pairing and generated type name conflicts.
    pub(crate) fn validate_enums<'a>(
        &'a self,
        generated_type_names: &mut HashSet<&'a str>,
    ) -> Result<(), GeneratorError> {
        match (&self.call_enum, &self.reply_enum) {
            (Some(call_enum), Some(reply_enum)) => {
                for enum_name in [call_enum.as_str(), reply_enum.as_str()] {
                    if !generated_type_names.insert(enum_name) {
                        return Err(GeneratorError::schema(format!(
                            "service enum `{enum_name}` conflicts with an existing type name"
                        )));
                    }
                }
            }
            (None, None) => {}
            _ => {
                return Err(GeneratorError::schema(format!(
                    "interface {} must define both call_enum and reply_enum",
                    self.name
                )));
            }
        }
        Ok(())
    }

    /// Validates this interface's struct, field mappings, callback coverage, and service calls.
    pub(crate) fn validate_against(
        &self,
        schema: &Schema,
        resolver: &Resolver<'_, '_>,
    ) -> Result<(), GeneratorError> {
        let Some(struct_def) = schema.find_struct(&self.struct_name) else {
            return Err(GeneratorError::schema(format!(
                "interface {} references unknown struct `{}`",
                self.name, self.struct_name
            )));
        };
        for required in ["struct_size", "abi_major", "abi_minor"] {
            if struct_def.fields.iter().all(|field| field.name != required) {
                return Err(GeneratorError::schema(format!(
                    "interface {} struct {} is missing `{required}`",
                    self.name, self.struct_name
                )));
            }
        }
        let Some(context_field) = struct_def
            .fields
            .iter()
            .find(|field| field.name == self.context_field)
        else {
            return Err(GeneratorError::schema(format!(
                "interface {} context field `{}` is missing from {}",
                self.name, self.context_field, self.struct_name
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
                self.name, self.context_field
            )));
        }
        let mut mapped_fields = HashSet::new();
        let mut methods = HashSet::new();
        for mapping in &self.callbacks {
            if !methods.insert(mapping.method.as_str()) {
                return Err(GeneratorError::schema(format!(
                    "interface {} has duplicate method `{}`",
                    self.name, mapping.method
                )));
            }
            if !mapped_fields.insert(mapping.field.as_str()) {
                return Err(GeneratorError::schema(format!(
                    "interface {} maps field `{}` twice",
                    self.name, mapping.field
                )));
            }
            let Some(field) = struct_def
                .fields
                .iter()
                .find(|field| field.name == mapping.field)
            else {
                return Err(GeneratorError::schema(format!(
                    "interface {} maps missing field `{}` on {}",
                    self.name, mapping.field, struct_def.name
                )));
            };
            let field_type = AbiType::parse(&field.abi_type)?;
            if field_type != AbiType::Named(mapping.callback.clone()) {
                return Err(GeneratorError::schema(format!(
                    "interface {} field `{}` must have callback type `{}`",
                    self.name, mapping.field, mapping.callback
                )));
            }
            let Some(callback) = schema.find_callback(&mapping.callback) else {
                return Err(GeneratorError::schema(format!(
                    "interface {} references unknown callback `{}`",
                    self.name, mapping.callback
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
                        self.name, callback.name
                    )));
                }
                "error" => {
                    return Err(GeneratorError::schema(format!(
                        "interface {} callback `{}` uses panic=error but does not return i32",
                        self.name, callback.name
                    )));
                }
                other => {
                    return Err(GeneratorError::schema(format!(
                        "interface {} has unknown panic policy `{other}`",
                        self.name
                    )));
                }
            }
        }
        for field in &struct_def.fields {
            let ty = AbiType::parse(&field.abi_type)?;
            let is_callback = match &ty {
                AbiType::Named(name) => resolver.tables().callbacks.contains(name.as_str()),
                _ => false,
            };
            if is_callback {
                if !mapped_fields.contains(field.name.as_str()) {
                    return Err(GeneratorError::schema(format!(
                        "interface {} does not map callback field `{}`",
                        self.name, field.name
                    )));
                }
            } else if !matches!(
                field.name.as_str(),
                "struct_size" | "abi_major" | "abi_minor"
            ) && field.name != self.context_field
            {
                return Err(GeneratorError::schema(format!(
                    "interface {} struct {} has unsupported field `{}`",
                    self.name, struct_def.name, field.name
                )));
            }
        }
        for mapping in &self.callbacks {
            if !struct_def
                .fields
                .iter()
                .any(|field| field.name == mapping.field)
            {
                return Err(GeneratorError::schema(format!(
                    "interface {} maps field `{}` not present on {}",
                    self.name, mapping.field, struct_def.name
                )));
            }
        }
        if self.call_enum.is_some() {
            self.validate_service_interface(schema, resolver)?;
        } else {
            if self.multiple {
                return Err(GeneratorError::schema(format!(
                    "interface {} sets multiple without call_enum/reply_enum",
                    self.name
                )));
            }
            if self.callbacks.iter().any(|mapping| mapping.call.is_some()) {
                return Err(GeneratorError::schema(format!(
                    "interface {} defines callback call metadata without call_enum/reply_enum",
                    self.name
                )));
            }
        }
        Ok(())
    }

    fn validate_service_interface(
        &self,
        schema: &Schema,
        resolver: &Resolver<'_, '_>,
    ) -> Result<(), GeneratorError> {
        let Some(owned) = schema
            .rust_structs
            .iter()
            .find(|item| item.source == self.struct_name)
        else {
            return Err(GeneratorError::schema(format!(
                "service interface {} requires an owned rust struct sourced from {}",
                self.name, self.struct_name
            )));
        };
        let context_field = owned
            .fields
            .iter()
            .find(|field| field.name == self.context_field);
        match context_field {
            Some(field) if field.kind == "copy" => {}
            _ => {
                return Err(GeneratorError::schema(format!(
                    "service interface {} owned struct {} must copy context field `{}`",
                    self.name, owned.name, self.context_field
                )));
            }
        }
        let mut call_variants = HashSet::new();
        let mut reply_variants: HashMap<&str, &str> = HashMap::new();
        for mapping in &self.callbacks {
            if !owned
                .fields
                .iter()
                .any(|field| field.name == mapping.field && field.kind == "copy")
            {
                return Err(GeneratorError::schema(format!(
                    "service interface {} owned struct {} must copy callback field `{}`",
                    self.name, owned.name, mapping.field
                )));
            }
            let Some(call) = &mapping.call else {
                return Err(GeneratorError::schema(format!(
                    "service interface {} callback `{}` is missing call metadata",
                    self.name, mapping.field
                )));
            };
            call.validate()?;
            if !call_variants.insert(call.variant.as_str()) {
                return Err(GeneratorError::schema(format!(
                    "service interface {} has duplicate call variant `{}`",
                    self.name, call.variant
                )));
            }
            let callback = schema
                .find_callback(&mapping.callback)
                .ok_or_else(|| GeneratorError::schema("missing callback"))?;
            call.validate_against(callback, resolver)?;
            let kind = call.reply.kind.as_str();
            if let Some(previous) = reply_variants.insert(call.reply.variant.as_str(), kind)
                && (previous != kind || kind != "done")
            {
                return Err(GeneratorError::schema(format!(
                    "service interface {} has duplicate reply variant `{}`",
                    self.name, call.reply.variant
                )));
            }
        }
        Ok(())
    }
}

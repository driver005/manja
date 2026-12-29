//! ABI type validation against collected declaration names.

use crate::error::GeneratorError;
use crate::types::{NameTables, Scalar};

use super::abi::AbiType;
use super::model::Schema;

/// Resolves and validates ABI type spellings against a schema's name tables.
pub(crate) struct Resolver<'a, 'b> {
    schema: &'a Schema,
    tables: &'b NameTables<'a>,
}

impl<'a, 'b> Resolver<'a, 'b> {
    /// Creates a resolver over a schema and its collected name tables.
    pub(crate) fn new(schema: &'a Schema, tables: &'b NameTables<'a>) -> Self {
        Self { schema, tables }
    }

    /// Returns the owning schema.
    pub(crate) fn schema(&self) -> &'a Schema {
        self.schema
    }

    /// Returns the collected declaration names.
    pub(crate) fn tables(&self) -> &'b NameTables<'a> {
        self.tables
    }

    /// Parses and validates one ABI type expression.
    pub(crate) fn validate_type(
        &self,
        text: &str,
        allow_void: bool,
        allow_callback: bool,
    ) -> Result<AbiType, GeneratorError> {
        let ty = AbiType::parse(text)?;
        self.validate_parsed_type(&ty, allow_void, allow_callback)?;
        Ok(ty)
    }

    fn validate_parsed_type(
        &self,
        ty: &AbiType,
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
                if matches!(target.as_ref(), AbiType::Named(name) if self.tables.callbacks.contains(name.as_str()))
                {
                    return Err(GeneratorError::schema(
                        "function-pointer callback types must be used directly, not behind a pointer",
                    ));
                }
                self.validate_parsed_type(target, false, false)?;
            }
            AbiType::Named(name) => {
                if self.tables.callbacks.contains(name.as_str()) {
                    if !allow_callback {
                        return Err(GeneratorError::schema(format!(
                            "callback type `{name}` is not valid here"
                        )));
                    }
                } else if !self.tables.structs.contains(name.as_str())
                    && !self.tables.aliases.contains(name.as_str())
                {
                    return Err(GeneratorError::schema(format!("unknown ABI type `{name}`")));
                }
            }
        }
        Ok(())
    }

    /// Returns true when `ty` is a valid mutable out-pointer target.
    pub(crate) fn is_out_target_type(&self, ty: &AbiType) -> Result<bool, GeneratorError> {
        match ty {
            AbiType::Scalar(_) | AbiType::Pointer { .. } => Ok(true),
            AbiType::Named(name) if self.tables.aliases.contains(name.as_str()) => {
                let alias = self
                    .schema
                    .aliases
                    .iter()
                    .find(|alias| alias.name == *name)
                    .ok_or_else(|| GeneratorError::schema("missing alias"))?;
                let inner = AbiType::parse(&alias.abi_type)?;
                self.is_out_target_type(&inner)
            }
            _ => Ok(false),
        }
    }

    /// Returns true when `ty` can be marshalled by value through a service call.
    pub(crate) fn is_copy_type(&self, ty: &AbiType) -> Result<bool, GeneratorError> {
        match ty {
            AbiType::Scalar(Scalar::CVoid) => Ok(false),
            AbiType::Scalar(_) => Ok(true),
            AbiType::Named(name) if self.tables.aliases.contains(name.as_str()) => {
                let alias = self
                    .schema
                    .aliases
                    .iter()
                    .find(|alias| alias.name == *name)
                    .ok_or_else(|| GeneratorError::schema("missing alias"))?;
                let inner = AbiType::parse(&alias.abi_type)?;
                match &inner {
                    AbiType::Named(next) if self.tables.aliases.contains(next.as_str()) => {
                        self.is_copy_type(&inner)
                    }
                    _ => Ok(matches!(inner, AbiType::Scalar(_))),
                }
            }
            AbiType::Named(name) => Ok(self
                .schema
                .find_struct(name)
                .is_some_and(|item| item.rust_derives.iter().any(|derive| derive == "Copy"))),
            _ => Ok(false),
        }
    }
}

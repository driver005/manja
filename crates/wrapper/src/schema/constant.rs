//! Constant schema validation.

use crate::error::GeneratorError;
use crate::types::{Constant, ConstantValue};

impl Constant {
    /// Validates kind-specific constant rules and returns the exported C macro name.
    pub(crate) fn validate_against(&self) -> Result<Option<&str>, GeneratorError> {
        match self.kind.as_str() {
            "int" => {
                let rust_type = self.rust_type.as_deref().ok_or_else(|| {
                    GeneratorError::schema(format!(
                        "integer constant {}::{} is missing rust_type",
                        self.group, self.name
                    ))
                })?;
                let value = match &self.value {
                    Some(ConstantValue::Int(value)) => *value,
                    _ => {
                        return Err(GeneratorError::schema(format!(
                            "integer constant {}::{} requires an integer value",
                            self.group, self.name
                        )));
                    }
                };
                match rust_type {
                    "u32" => {
                        if value < 0 || value > i64::from(u32::MAX) {
                            return Err(GeneratorError::schema(format!(
                                "constant {}::{} value {value} is out of u32 range",
                                self.group, self.name
                            )));
                        }
                    }
                    "i32" => {
                        if value < i64::from(i32::MIN) || value > i64::from(i32::MAX) {
                            return Err(GeneratorError::schema(format!(
                                "constant {}::{} value {value} is out of i32 range",
                                self.group, self.name
                            )));
                        }
                    }
                    other => {
                        return Err(GeneratorError::schema(format!(
                            "unsupported integer constant rust_type `{other}`"
                        )));
                    }
                }
                Ok(Some(self.require_c_name()?))
            }
            "bytes" => {
                let value = match &self.value {
                    Some(ConstantValue::Str(value)) => value,
                    _ => {
                        return Err(GeneratorError::schema(format!(
                            "bytes constant {}::{} requires a string value",
                            self.group, self.name
                        )));
                    }
                };
                if value.contains('\0') {
                    return Err(GeneratorError::schema(format!(
                        "bytes constant {}::{} must not contain NUL",
                        self.group, self.name
                    )));
                }
                Ok(Some(self.require_c_name()?))
            }
            "header_text" => {
                if self.value.is_some() || self.c_name.is_some() {
                    return Err(GeneratorError::schema(format!(
                        "header_text constant {}::{} must not define value or c_name",
                        self.group, self.name
                    )));
                }
                Ok(None)
            }
            other => Err(GeneratorError::schema(format!(
                "unknown constant kind `{other}` for {}::{}",
                self.group, self.name
            ))),
        }
    }

    fn require_c_name(&self) -> Result<&str, GeneratorError> {
        let Some(c_name) = self.c_name.as_deref() else {
            return Err(GeneratorError::schema(format!(
                "constant {}::{} is missing c_name",
                self.group, self.name
            )));
        };
        Ok(c_name)
    }
}

//! Callback schema validation.

use std::collections::HashSet;

use crate::error::GeneratorError;
use crate::types::CallbackDef;

use super::resolver::Resolver;

impl CallbackDef {
    /// Validates callback return and parameter types, names, and context placement.
    pub(crate) fn validate_against(
        &self,
        resolver: &Resolver<'_, '_>,
    ) -> Result<(), GeneratorError> {
        if self.returns != "void" {
            resolver.validate_type(&self.returns, false, false)?;
        }
        let mut names = HashSet::new();
        let mut saw_context = false;
        for (index, param) in self.params.iter().enumerate() {
            if !names.insert(param.name.as_str()) {
                return Err(GeneratorError::schema(format!(
                    "callback {} has duplicate parameter `{}`",
                    self.name, param.name
                )));
            }
            resolver.validate_type(&param.abi_type, false, false)?;
            if param.context {
                if index != 0 || saw_context {
                    return Err(GeneratorError::schema(format!(
                        "callback {} context parameter must be the first and only context parameter",
                        self.name
                    )));
                }
                saw_context = true;
            }
        }
        Ok(())
    }
}

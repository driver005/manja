//! Type alias schema validation.

use crate::error::GeneratorError;
use crate::types::TypeAliasDef;

use super::resolver::Resolver;

impl TypeAliasDef {
    /// Validates the alias target type against the schema name tables.
    pub(crate) fn validate_against(
        &self,
        resolver: &Resolver<'_, '_>,
    ) -> Result<(), GeneratorError> {
        let _ty = resolver.validate_type(&self.abi_type, false, false)?;
        Ok(())
    }
}

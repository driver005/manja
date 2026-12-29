//! One generated handler/glue interface.

use serde::Deserialize;

use crate::mapping::InterfaceCallback;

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

impl InterfaceDef {
    /// Creates an interface definition with its identifiers, documentation, and callback mappings.
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        struct_name: impl Into<String>,
        context_field: impl Into<String>,
        trait_name: impl Into<String>,
        glue_name: impl Into<String>,
        doc: impl Into<String>,
        callbacks: Vec<InterfaceCallback>,
    ) -> Self {
        Self {
            name: name.into(),
            struct_name: struct_name.into(),
            context_field: context_field.into(),
            trait_name: trait_name.into(),
            glue_name: glue_name.into(),
            doc: doc.into(),
            callbacks,
        }
    }

    /// Consumes the definition; it is a pure value with no external resources.
    pub fn destroy(self) {}
}

use super::*;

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

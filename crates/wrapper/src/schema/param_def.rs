use super::*;

/// One callback parameter.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParamDef {
    /// Parameter name.
    pub name: String,
    /// ABI-safe type.
    #[serde(rename = "type")]
    pub abi_type: String,
    /// Marks the raw handler context pointer excluded from trait methods.
    #[serde(default)]
    pub context: bool,
}

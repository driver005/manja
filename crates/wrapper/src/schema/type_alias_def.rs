use super::*;

/// One named scalar type alias.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypeAliasDef {
    /// Alias name in both C and Rust.
    pub name: String,
    /// Underlying type.
    #[serde(rename = "type")]
    pub abi_type: String,
    /// Documentation comment.
    pub doc: String,
}

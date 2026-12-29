use super::*;

/// One struct field.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldDef {
    /// Field name.
    pub name: String,
    /// Field type.
    #[serde(rename = "type")]
    pub abi_type: String,
    /// Optional field documentation.
    #[serde(default)]
    pub doc: String,
}

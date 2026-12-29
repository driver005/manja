use super::*;

/// One ABI-wide constant.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Constant {
    /// Rust associated constant group (`PluginAbi`).
    pub group: String,
    /// Rust constant name.
    pub name: String,
    /// C macro name when emitted in the header.
    #[serde(default)]
    pub c_name: Option<String>,
    /// Constant kind: `int`, `bytes`, or `header_text`.
    pub kind: String,
    /// Rust scalar type for integer constants.
    #[serde(default)]
    pub rust_type: Option<String>,
    /// Integer or string value.
    #[serde(default)]
    pub value: Option<ConstantValue>,
    /// C integer suffix such as `u`.
    #[serde(default)]
    pub c_suffix: Option<String>,
    /// Documentation comment.
    pub doc: String,
}

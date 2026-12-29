use super::*;

/// One function-pointer callback typedef.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CallbackDef {
    /// Typedef/alias name in both C and Rust.
    pub name: String,
    /// Documentation comment.
    pub doc: String,
    /// Return type, or `void`.
    pub returns: String,
    /// Parameter list in order.
    #[serde(default)]
    pub params: Vec<ParamDef>,
}

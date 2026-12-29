//! One struct definition in exact field order.

use serde::Deserialize;

use crate::field::FieldDef;

/// One struct definition in exact field order.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StructDef {
    /// Struct name in both C and Rust.
    pub name: String,
    /// Documentation comment.
    pub doc: String,
    /// Rust derives for the generated `#[repr(C)]` struct.
    #[serde(default)]
    pub rust_derives: Vec<String>,
    /// Generated helper templates (`empty`, `manja_string`, etc.).
    #[serde(default)]
    pub helpers: Vec<String>,
    /// Fields in exact layout order.
    pub fields: Vec<FieldDef>,
}

impl StructDef {
    /// Creates a struct definition with its name, documentation, and ordered fields; derives and
    /// helper templates start empty.
    #[must_use]
    pub fn new(name: impl Into<String>, doc: impl Into<String>, fields: Vec<FieldDef>) -> Self {
        Self {
            name: name.into(),
            doc: doc.into(),
            rust_derives: Vec::new(),
            helpers: Vec::new(),
            fields,
        }
    }

    /// Consumes the definition; it is a pure value with no external resources.
    pub fn destroy(self) {}
}

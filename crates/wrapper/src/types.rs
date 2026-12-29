//! Schema data types for the ABI definition.

use serde::Deserialize;

/// Parsed CLI subcommand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::Subcommand)]
pub(crate) enum Command {
    /// Render generated files into the workspace.
    Generate,
    /// Verify checked-in generated files match the schema.
    Check,
}

/// Constant literal value.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum ConstantValue {
    /// Integer literal.
    Int(i64),
    /// String literal.
    Str(String),
}

/// Scalar ABI leaf types.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scalar {
    /// `uint8_t`.
    U8,
    /// `int32_t`.
    I32,
    /// `uint32_t`.
    U32,
    /// `uint64_t`.
    U64,
    /// `size_t`.
    Usize,
    /// `char`.
    CChar,
    /// `void`.
    CVoid,
}

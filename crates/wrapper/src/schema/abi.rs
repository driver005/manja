//! Parsed ABI type expressions.

use crate::error::GeneratorError;
use crate::types::Scalar;

use super::model::Schema;

/// Parsed ABI type expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AbiType {
    /// `void` (only valid as callback return type).
    Void,
    /// Scalar leaf.
    Scalar(Scalar),
    /// Pointer layer.
    Pointer {
        /// True for `*mut`, false for `*const`.
        mutable: bool,
        /// Pointee type.
        target: Box<AbiType>,
    },
    /// Named struct, alias, or callback resolved against the schema.
    Named(String),
}

impl AbiType {
    /// Parses a schema type expression such as `*const ManjaString`.
    pub fn parse(text: &str) -> Result<Self, GeneratorError> {
        let text = text.trim();
        if let Some(rest) = text.strip_prefix("*const ") {
            return Ok(Self::Pointer {
                mutable: false,
                target: Box::new(Self::parse(rest)?),
            });
        }
        if let Some(rest) = text.strip_prefix("*mut ") {
            return Ok(Self::Pointer {
                mutable: true,
                target: Box::new(Self::parse(rest)?),
            });
        }
        let scalar = match text {
            "void" => return Ok(Self::Void),
            "u8" => Scalar::U8,
            "i32" => Scalar::I32,
            "u32" => Scalar::U32,
            "u64" => Scalar::U64,
            "usize" => Scalar::Usize,
            "c_char" => Scalar::CChar,
            "c_void" => Scalar::CVoid,
            other => {
                if !Schema::is_identifier(other) {
                    return Err(GeneratorError::schema(format!("invalid ABI type `{text}`")));
                }
                return Ok(Self::Named(other.to_owned()));
            }
        };
        Ok(Self::Scalar(scalar))
    }

    /// Returns the Rust spelling for this type.
    #[must_use]
    pub fn rust_type(&self) -> String {
        match self {
            Self::Void => "()".to_owned(),
            Self::Scalar(Scalar::U8) => "u8".to_owned(),
            Self::Scalar(Scalar::I32) => "i32".to_owned(),
            Self::Scalar(Scalar::U32) => "u32".to_owned(),
            Self::Scalar(Scalar::U64) => "u64".to_owned(),
            Self::Scalar(Scalar::Usize) => "usize".to_owned(),
            Self::Scalar(Scalar::CChar) => "c_char".to_owned(),
            Self::Scalar(Scalar::CVoid) => "c_void".to_owned(),
            Self::Pointer { mutable, target } => format!(
                "*{} {}",
                if *mutable { "mut" } else { "const" },
                target.rust_type()
            ),
            Self::Named(name) => name.clone(),
        }
    }

    /// Returns the C type spelling for this type.
    #[must_use]
    pub fn c_type(&self) -> String {
        match self {
            Self::Void => "void".to_owned(),
            Self::Scalar(Scalar::U8) => "uint8_t".to_owned(),
            Self::Scalar(Scalar::I32) => "int32_t".to_owned(),
            Self::Scalar(Scalar::U32) => "uint32_t".to_owned(),
            Self::Scalar(Scalar::U64) => "uint64_t".to_owned(),
            Self::Scalar(Scalar::Usize) => "size_t".to_owned(),
            Self::Scalar(Scalar::CChar) => "char".to_owned(),
            Self::Scalar(Scalar::CVoid) => "void".to_owned(),
            Self::Pointer { mutable, target } => {
                let inner = target.c_type();
                if *mutable {
                    if inner.ends_with('*') {
                        format!("{inner}*")
                    } else {
                        format!("{inner} *")
                    }
                } else if inner.ends_with('*') {
                    format!("{inner} const *")
                } else {
                    format!("const {inner} *")
                }
            }
            Self::Named(name) => name.clone(),
        }
    }

    /// Returns a C declaration of `name` with this type.
    #[must_use]
    pub fn c_decl(&self, name: &str) -> String {
        let ty = self.c_type();
        if ty.ends_with('*') {
            format!("{ty}{name}")
        } else {
            format!("{ty} {name}")
        }
    }
}

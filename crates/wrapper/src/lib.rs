//! Manja plugin ABI schema generator.
//!
//! The hand-written schema in `abi/plugin.v1.toml` is the single source of
//! truth for `include/manja/plugin.h`, the generated `abi` contract crate, and
//! the host/plugin glue trampolines. This crate is a generator-only dependency
//! and is not linked into runtime, app, or plugins.

mod cli;
mod emit_c;
mod emit_glue;
mod emit_rust;
mod emit_tests;
mod error;
mod generator;
mod rust_support;
mod schema;

pub use cli::Cli;
pub use error::GeneratorError;
pub use generator::Generator;
pub use schema::{
    AbiType, CallbackDef, Constant, ConstantValue, FieldDef, InterfaceCallback, InterfaceDef,
    Outputs, ParamDef, Scalar, Schema, StatusCode, StructDef, TypeAliasDef,
};

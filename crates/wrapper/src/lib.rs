//! Manja plugin ABI schema generator.
//!
//! The hand-written schema in `abi/plugin.v1.toml` is the single source of
//! truth for `include/manja/plugin.h`, the generated `abi` contract crate, and
//! the host/plugin glue trampolines. This crate is a generator-only dependency
//! and is not linked into runtime, app, or plugins.

mod alias;
mod callback;
mod cli;
mod constant;
mod consts;
mod emit;
mod error;
mod field;
mod generator;
mod interface;
mod mapping;
mod param;
mod schema;
mod status;
mod structure;
mod support;
mod types;

pub use cli::Cli;
pub use error::GeneratorError;
pub use generator::Generator;
pub use schema::{
    AbiType, CallbackDef, Constant, ConstantValue, FieldDef, InterfaceCallback, InterfaceDef,
    Outputs, ParamDef, Scalar, Schema, StatusCode, StructDef, TypeAliasDef,
};

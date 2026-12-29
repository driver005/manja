//! Manja plugin ABI schema generator.
//!
//! The hand-written schema in `abi/plugin.v1.toml` is the single source of
//! truth for `include/manja/plugin.h`, the generated `abi` contract crate, and
//! the host/plugin glue trampolines. This crate is a generator-only dependency
//! and is not linked into runtime, app, or plugins.

mod cli;
mod consts;
mod emit;
mod error;
mod generator;
mod schema;
mod support;
mod types;

pub use cli::Cli;
pub use error::GeneratorError;
pub use generator::Generator;
pub use schema::{AbiType, Outputs, Schema};
pub use types::{
    CallbackDef, Constant, ConstantValue, FieldDef, InterfaceCallback, InterfaceDef, ParamDef,
    RustFieldDef, RustRequireDef, RustStructDef, RustValidateDef, Scalar, ServiceArgDef,
    ServiceCallDef, ServiceReplyDef, StatusCode, StructDef, TypeAliasDef,
};

//! ABI schema model, parsing, and validation.

mod abi;
mod alias;
mod callback;
mod constant;
mod interface;
mod model;
mod outputs;
mod resolver;
mod rust;
mod service;
mod structs;

pub use abi::AbiType;
pub use model::Schema;
pub use outputs::Outputs;

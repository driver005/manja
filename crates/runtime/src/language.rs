//! Host-owned language registry with stable C descriptor pointers.

pub use crate::types::LanguageInfo;
pub(crate) use registry::LanguageRegistry;
pub(crate) use slot::LanguageSlot;
mod registry;
mod slot;

#[cfg(test)]
#[path = "../tests/registry.rs"]
mod tests;

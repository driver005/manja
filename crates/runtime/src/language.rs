//! Host-owned language registry with stable C descriptor pointers.

use std::collections::HashMap;
use std::mem;
use std::path::Path;
use std::ptr;

use abi::{ManjaBracketPairV1, ManjaLanguageDescriptorV1, ManjaString, PluginAbi};

use crate::abi::LanguageDescriptorReader;
use crate::types::ValidatedLanguage;

// SAFETY: every pointer inside StoredLanguage points into immutable,
// host-owned allocations kept alive with the struct; descriptor is immutable
// after construction. Access to the registry is synchronized by RwLock.

pub use crate::types::{BracketPairInfo, LanguageInfo};
pub(crate) use stored::StoredLanguage;
mod stored;
pub(crate) use registry::LanguageRegistry;
mod registry;

#[cfg(test)]
#[path = "../tests/registry.rs"]
mod tests;

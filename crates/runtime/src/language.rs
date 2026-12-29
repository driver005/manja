//! Host-owned language registry with stable C descriptor pointers.

use std::collections::HashMap;
use std::mem;
use std::path::Path;
use std::ptr;

use abi::{ManjaBracketPairV1, ManjaLanguageDescriptorV1, ManjaString, PluginAbi};

use crate::abi::{LanguageDescriptorReader, ValidatedLanguage};

/// One bracket pair in a language description.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BracketPairInfo {
    pub open: String,
    pub close: String,
}

// SAFETY: every pointer inside StoredLanguage points into immutable,
// host-owned allocations kept alive with the struct; descriptor is immutable
// after construction. Access to the registry is synchronized by RwLock.

pub use language_info::LanguageInfo;
mod language_info;
pub(crate) use stored_language::StoredLanguage;
mod stored_language;
pub(crate) use language_registry::LanguageRegistry;
mod language_registry;

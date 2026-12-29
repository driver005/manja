//! Validation helpers for C ABI descriptors crossing into the host.

use std::mem;
use std::ptr;

use abi::{
    ManjaLanguageDescriptorV1, ManjaPluginDescriptorV1, ManjaStatus, ManjaString,
    ManjaSyntaxServiceV1, PluginAbi,
};

use crate::error::RuntimeError;
use crate::manifest::PluginIds;

/// Maximum number of bytes copied from one borrowed ABI string.
const MAX_STRING_BYTES: usize = 16 * 1024 * 1024;
/// Maximum number of entries copied from one borrowed ABI array.
const MAX_ARRAY_ITEMS: usize = 65_536;

/// Validated plugin descriptor with host-owned metadata.
pub(crate) struct CopiedPluginDescriptor {
    pub(crate) descriptor: ManjaPluginDescriptorV1,
    pub(crate) id: String,
    pub(crate) version: String,
}

pub(crate) use abi_reader::AbiReader;
mod abi_reader;
use descriptor_versions::DescriptorVersions;
mod descriptor_versions;
pub(crate) use plugin_descriptor_validator::PluginDescriptorValidator;
mod plugin_descriptor_validator;
pub(crate) use language_descriptor_reader::LanguageDescriptorReader;
mod language_descriptor_reader;
pub(crate) use validated_language::ValidatedLanguage;
mod validated_language;
pub(crate) use syntax_service_reader::SyntaxServiceReader;
mod syntax_service_reader;

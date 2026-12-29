//! Type-only definitions for ABI validation.

use abi::ManjaPluginDescriptorV1;

/// Validated plugin descriptor with host-owned metadata.
pub(crate) struct CopiedPluginDescriptor {
    pub(crate) descriptor: ManjaPluginDescriptorV1,
    pub(crate) id: String,
    pub(crate) version: String,
}

/// Validated language metadata plus grammar callback.
pub(crate) struct ValidatedLanguage {
    pub(crate) info: crate::language::LanguageInfo,
    pub(crate) get_grammar: Option<unsafe extern "C" fn() -> *const std::ffi::c_void>,
}

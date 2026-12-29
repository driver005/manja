use std::mem::size_of;

use abi::{
    ManjaHostApiV1, ManjaLanguageDescriptorV1, ManjaPluginDescriptorV1, ManjaStatus, PluginAbi,
};

use crate::consts::{
    BLOCK_COMMENT, BRACKETS, DISPLAY_NAME, EXTENSIONS, FILENAMES, GRAMMAR, LANGUAGE_ID,
    LINE_COMMENT, PLUGIN_ID, PLUGIN_VERSION, QUERIES,
};
use crate::factory::DescriptorFactory;
use crate::spec::LanguageSpec;
use crate::types::SyncStatic;

/// Static metadata and lifecycle entry points for the `language.markdown_inline` plugin.
#[derive(Debug, Clone, Copy, Default)]
pub struct LanguagePlugin;

impl LanguagePlugin {
    /// Creates a stateless language plugin value.
    pub const fn new() -> Self {
        Self
    }

    /// Releases this stateless plugin value.
    pub const fn destroy(self) {}

    /// Returns the immutable static plugin descriptor.
    #[must_use]
    pub fn descriptor() -> &'static ManjaPluginDescriptorV1 {
        &PLUGIN_DESCRIPTOR.0
    }

    /// Returns the immutable static language descriptor registered on activation.
    #[must_use]
    pub fn language() -> &'static ManjaLanguageDescriptorV1 {
        &LANGUAGE_DESCRIPTOR.0
    }

    /// Validates the host API table and registers this plugin's static language
    /// descriptor with the host.
    ///
    /// # Safety
    ///
    /// `host` must be null or point to a valid `ManjaHostApiV1` struct for the
    /// duration of the call.
    pub(crate) unsafe extern "C" fn activate(host: *const ManjaHostApiV1) -> i32 {
        let Some(host) = (unsafe { host.as_ref() }) else {
            return ManjaStatus::INVALID_ARGUMENT;
        };
        if host.abi_major != PluginAbi::MAJOR
            || host.struct_size < size_of::<ManjaHostApiV1>() as u32
        {
            return ManjaStatus::ABI_MISMATCH;
        }
        let Some(register_language) = host.register_language else {
            return ManjaStatus::UNSUPPORTED;
        };
        // SAFETY: registration borrows the immutable static language descriptor
        // for the process lifetime and forwards the host-owned context pointer.
        unsafe { register_language(host.host, std::ptr::from_ref(Self::language())) }
    }

    /// Deactivates the plugin.
    ///
    /// # Safety
    ///
    /// Always safe to call; the plugin owns no runtime state to release.
    pub(crate) unsafe extern "C" fn deactivate() -> i32 {
        ManjaStatus::OK
    }
}

static LANGUAGE_DESCRIPTOR: SyncStatic<ManjaLanguageDescriptorV1> = SyncStatic::new(
    LanguageSpec::new(
        LANGUAGE_ID,
        DISPLAY_NAME,
        EXTENSIONS,
        FILENAMES,
        LINE_COMMENT,
        BLOCK_COMMENT,
        BRACKETS,
        QUERIES,
        GRAMMAR,
    )
    .into_descriptor(),
);

static PLUGIN_DESCRIPTOR: SyncStatic<ManjaPluginDescriptorV1> = SyncStatic::new(
    DescriptorFactory::plugin(PLUGIN_ID, PLUGIN_VERSION, LanguagePlugin::activate),
);

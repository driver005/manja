//! Loading and ownership of dynamic plugin libraries.

use std::path::Path;

use abi::{
    AbiError, ManjaPluginDescriptorFn, ManjaPluginDescriptorV1, PluginAbi, PluginDescriptor,
};
use libloading::Library;

use crate::error::RuntimeError;

/// Owns a loaded plugin library and its host-owned descriptor.
pub(crate) struct PluginLoader {
    _library: Library,
    descriptor: PluginDescriptor,
}

#[cfg(test)]
#[path = "../tests/loader.rs"]
mod tests;

impl PluginLoader {
    /// Loads a dynamic plugin library, resolves its descriptor entry point,
    /// converts the plugin descriptor, and keeps the library owned.
    pub(crate) fn new(path: &Path) -> Result<Self, RuntimeError> {
        // SAFETY: loading arbitrary plugin code is the purpose of this call.
        let library = unsafe { Library::new(path) }.map_err(|error| RuntimeError::LibraryLoad {
            path: path.to_path_buf(),
            message: error.to_string(),
        })?;
        let entry_result =
            unsafe { library.get::<ManjaPluginDescriptorFn>(PluginAbi::ENTRY_SYMBOL) };
        let descriptor_pointer = match entry_result {
            Ok(symbol) => {
                let entry = *symbol;
                // SAFETY: canonical entry point returns a borrowed descriptor
                // whose backing library is kept alive by `library`.
                unsafe { entry() }
            }
            Err(_) => {
                return Err(RuntimeError::MissingSymbol {
                    path: path.to_path_buf(),
                    symbol: "manja_plugin_descriptor_v1".to_owned(),
                });
            }
        };
        // SAFETY: descriptor pointer comes from the loaded plugin and the
        // local `library` remains alive through conversion.
        let descriptor = unsafe { ManjaPluginDescriptorV1::to_rust(descriptor_pointer) }
            .map_err(Self::map_error)?;
        Ok(Self {
            _library: library,
            descriptor,
        })
    }

    /// Consumes the loader and releases its library and copied descriptor.
    pub(crate) fn destroy(self) {
        let Self {
            _library,
            descriptor,
        } = self;
        drop(descriptor);
        drop(_library);
    }

    /// Returns the host-owned plugin descriptor.
    pub(crate) fn descriptor(&self) -> &PluginDescriptor {
        &self.descriptor
    }

    fn map_error(error: AbiError) -> RuntimeError {
        match error {
            AbiError::Invalid {
                plugin,
                field,
                message,
                ..
            } => RuntimeError::invalid_descriptor(plugin.as_deref(), field, message),
            AbiError::Size {
                target,
                expected,
                found,
            } => RuntimeError::abi_mismatch(
                format!("{target} struct_size"),
                expected.to_string(),
                found.to_string(),
            ),
            AbiError::Major {
                target,
                expected,
                found,
            } => RuntimeError::abi_mismatch(
                format!("{target} abi_major"),
                expected.to_string(),
                found.to_string(),
            ),
            AbiError::Minor {
                target,
                expected,
                found,
            } => RuntimeError::abi_mismatch(
                format!("{target} abi_minor"),
                expected.to_string(),
                found.to_string(),
            ),
        }
    }
}

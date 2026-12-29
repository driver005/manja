use super::*;

use crate::abi::PluginDescriptorValidator;

/// Owns a loaded dynamic plugin library and its validated descriptor.
///
/// The library stays mapped for as long as the runtime owns this value in the
/// plugin record. Descriptor strings, callback pointers, and grammar pointers
/// borrowed from the library therefore remain valid until the record drops.
/// Dropping the runtime drops records and releases their library handles.
pub(crate) struct PluginLibrary {
    _library: Library,
    pub(super) descriptor: crate::abi::CopiedPluginDescriptor,
}

impl PluginLibrary {
    pub(super) fn load(path: &Path) -> Result<Self, RuntimeError> {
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
        // local `library` remains alive through validation.
        let descriptor = unsafe { PluginDescriptorValidator::read(descriptor_pointer) }?;
        Ok(Self {
            _library: library,
            descriptor,
        })
    }
}

#[cfg(test)]
#[path = "../../tests/library.rs"]
mod tests;

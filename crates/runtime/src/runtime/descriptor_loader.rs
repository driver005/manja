use super::*;

/// Loads a dynamic plugin descriptor without ever unloading the library.
pub(super) struct DescriptorLoader;

impl DescriptorLoader {
    pub(super) fn load(path: &Path) -> Result<crate::abi::CopiedPluginDescriptor, RuntimeError> {
        // SAFETY: loading arbitrary plugin code is the purpose of this call.
        let library = unsafe { Library::new(path) }.map_err(|error| RuntimeError::LibraryLoad {
            path: path.to_path_buf(),
            message: error.to_string(),
        })?;
        // Plugin libraries stay loaded for the process lifetime. Leaking the
        // handle guarantees libloading never calls dlclose.
        let library: &'static Library = Box::leak(Box::new(library));
        let entry_result =
            unsafe { library.get::<ManjaPluginDescriptorFn>(PluginAbi::ENTRY_SYMBOL) };
        let descriptor_pointer = match entry_result {
            Ok(symbol) => {
                let entry = *symbol;
                // SAFETY: canonical entry point returns a borrowed descriptor
                // whose backing library stays loaded.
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
        // library is intentionally kept loaded.
        unsafe { PluginDescriptorValidator::read(descriptor_pointer) }
    }
}

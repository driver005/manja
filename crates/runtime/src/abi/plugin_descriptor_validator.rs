use super::*;

/// Validates plugin descriptors from static or dynamic sources.
pub(crate) struct PluginDescriptorValidator;

impl PluginDescriptorValidator {
    pub(super) fn check_value(
        descriptor: &ManjaPluginDescriptorV1,
    ) -> Result<(String, String), RuntimeError> {
        let expected_size = mem::size_of::<ManjaPluginDescriptorV1>() as u32;
        if descriptor.struct_size != expected_size {
            return Err(RuntimeError::abi_mismatch(
                "plugin descriptor struct_size",
                expected_size.to_string(),
                descriptor.struct_size.to_string(),
            ));
        }
        if descriptor.abi_major != PluginAbi::MAJOR {
            return Err(RuntimeError::abi_mismatch(
                "plugin descriptor abi_major",
                PluginAbi::MAJOR.to_string(),
                descriptor.abi_major.to_string(),
            ));
        }
        if descriptor.abi_minor > PluginAbi::MINOR {
            return Err(RuntimeError::abi_mismatch(
                "plugin descriptor abi_minor",
                PluginAbi::MINOR.to_string(),
                descriptor.abi_minor.to_string(),
            ));
        }
        // SAFETY: descriptor fields are borrowed for this call.
        let id =
            unsafe { AbiReader::string(descriptor.plugin_id, "plugin_id") }.map_err(|status| {
                RuntimeError::invalid_descriptor(
                    None,
                    "plugin_id",
                    format!("invalid UTF-8 or pointer (status {status})"),
                )
            })?;
        if !DescriptorVersions::valid_plugin_id(&id) {
            return Err(RuntimeError::invalid_descriptor(
                None,
                "plugin_id",
                format!("invalid plugin id {id:?}"),
            ));
        }
        // SAFETY: descriptor fields are borrowed for this call.
        let version =
            unsafe { AbiReader::string(descriptor.version, "version") }.map_err(|status| {
                RuntimeError::invalid_descriptor(
                    Some(&id),
                    "version",
                    format!("invalid UTF-8 or pointer (status {status})"),
                )
            })?;
        if !DescriptorVersions::valid_semver(&version) {
            return Err(RuntimeError::invalid_descriptor(
                Some(&id),
                "version",
                format!("invalid plugin version {version:?}"),
            ));
        }
        if descriptor.activate.is_none() {
            return Err(RuntimeError::invalid_descriptor(
                Some(&id),
                "activate",
                "activate function pointer must not be null",
            ));
        }
        Ok((id, version))
    }

    /// Validates an owned descriptor value.
    pub(crate) fn validate_value(
        descriptor: &ManjaPluginDescriptorV1,
    ) -> Result<(String, String), RuntimeError> {
        Self::check_value(descriptor)
    }

    /// Validates a descriptor pointer exported by a dynamic library.
    pub(crate) unsafe fn read(
        pointer: *const ManjaPluginDescriptorV1,
    ) -> Result<CopiedPluginDescriptor, RuntimeError> {
        if pointer.is_null() {
            return Err(RuntimeError::invalid_descriptor(
                None,
                "descriptor",
                "descriptor pointer must not be null",
            ));
        }
        // SAFETY: the descriptor pointer is supplied by the loaded plugin and
        // remains valid because plugin libraries are never unloaded.
        let struct_size = unsafe { (*pointer).struct_size };
        let expected_size = mem::size_of::<ManjaPluginDescriptorV1>() as u32;
        if struct_size != expected_size {
            return Err(RuntimeError::abi_mismatch(
                "plugin descriptor struct_size",
                expected_size.to_string(),
                struct_size.to_string(),
            ));
        }
        // SAFETY: descriptor layout is the current v1 layout after the size
        // check above.
        let descriptor = unsafe { ptr::read(pointer) };
        let (id, version) = Self::check_value(&descriptor)?;
        Ok(CopiedPluginDescriptor {
            descriptor,
            id,
            version,
        })
    }
}

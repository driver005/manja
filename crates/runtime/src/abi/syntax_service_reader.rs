use super::*;

/// Validates a syntax service vtable and copies it into host storage.
pub(crate) struct SyntaxServiceReader;

impl SyntaxServiceReader {
    pub(crate) unsafe fn read(
        pointer: *const ManjaSyntaxServiceV1,
    ) -> Result<ManjaSyntaxServiceV1, i32> {
        if pointer.is_null() {
            return Err(ManjaStatus::INVALID_ARGUMENT);
        }
        // SAFETY: descriptor pointer is valid for the callback duration.
        let struct_size = unsafe { (*pointer).struct_size };
        let expected_size = mem::size_of::<ManjaSyntaxServiceV1>() as u32;
        if struct_size != expected_size {
            return Err(ManjaStatus::ABI_MISMATCH);
        }
        // SAFETY: inspect ABI fields after exact layout check.
        let abi_major = unsafe { (*pointer).abi_major };
        let abi_minor = unsafe { (*pointer).abi_minor };
        if abi_major != PluginAbi::MAJOR || abi_minor > PluginAbi::MINOR {
            return Err(ManjaStatus::ABI_MISMATCH);
        }
        // SAFETY: full v1 vtable layout was verified.
        let service = unsafe { ptr::read(pointer) };
        if service.create_session.is_none()
            || service.apply_edit.is_none()
            || service.highlight.is_none()
            || service.destroy_session.is_none()
        {
            return Err(ManjaStatus::INVALID_ARGUMENT);
        }
        Ok(service)
    }
}

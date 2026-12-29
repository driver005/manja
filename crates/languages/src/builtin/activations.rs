use super::*;

pub(super) struct LanguageActivations;

impl LanguageActivations {
    /// # Safety
    ///
    /// `host` must be null or point to a valid host API struct for the duration
    /// of the call.
    pub(super) unsafe fn activate(
        host: *const ManjaHostApiV1,
        language: &'static ManjaLanguageDescriptorV1,
    ) -> i32 {
        let Some(host) = (unsafe { host.as_ref() }) else {
            return ManjaStatus::INVALID_ARGUMENT;
        };
        if host.abi_major != PluginAbi::MAJOR
            || host.struct_size < std::mem::size_of::<ManjaHostApiV1>() as u32
        {
            return ManjaStatus::ABI_MISMATCH;
        }
        let Some(register_language) = host.register_language else {
            return ManjaStatus::UNSUPPORTED;
        };
        unsafe { register_language(host.host, std::ptr::from_ref(language)) }
    }

    pub(super) unsafe extern "C" fn deactivate() -> i32 {
        ManjaStatus::OK
    }

    pub(super) unsafe extern "C" fn rust(host: *const ManjaHostApiV1) -> i32 {
        unsafe { Self::activate(host, &RUST_LANGUAGE.0) }
    }

    pub(super) unsafe extern "C" fn json(host: *const ManjaHostApiV1) -> i32 {
        unsafe { Self::activate(host, &JSON_LANGUAGE.0) }
    }

    pub(super) unsafe extern "C" fn markdown(host: *const ManjaHostApiV1) -> i32 {
        unsafe { Self::activate(host, &MARKDOWN_LANGUAGE.0) }
    }

    pub(super) unsafe extern "C" fn markdown_inline(host: *const ManjaHostApiV1) -> i32 {
        unsafe { Self::activate(host, &MARKDOWN_INLINE_LANGUAGE.0) }
    }

    pub(super) unsafe extern "C" fn toml(host: *const ManjaHostApiV1) -> i32 {
        unsafe { Self::activate(host, &TOML_LANGUAGE.0) }
    }

    pub(super) unsafe extern "C" fn typescript(host: *const ManjaHostApiV1) -> i32 {
        unsafe { Self::activate(host, &TYPESCRIPT_LANGUAGE.0) }
    }

    pub(super) unsafe extern "C" fn tsx(host: *const ManjaHostApiV1) -> i32 {
        unsafe { Self::activate(host, &TSX_LANGUAGE.0) }
    }

    pub(super) unsafe extern "C" fn python(host: *const ManjaHostApiV1) -> i32 {
        unsafe { Self::activate(host, &PYTHON_LANGUAGE.0) }
    }

    pub(super) unsafe extern "C" fn yaml(host: *const ManjaHostApiV1) -> i32 {
        unsafe { Self::activate(host, &YAML_LANGUAGE.0) }
    }

    pub(super) unsafe extern "C" fn bash(host: *const ManjaHostApiV1) -> i32 {
        unsafe { Self::activate(host, &BASH_LANGUAGE.0) }
    }

    pub(super) unsafe extern "C" fn javascript(host: *const ManjaHostApiV1) -> i32 {
        unsafe { Self::activate(host, &JAVASCRIPT_LANGUAGE.0) }
    }

    pub(super) unsafe extern "C" fn css(host: *const ManjaHostApiV1) -> i32 {
        unsafe { Self::activate(host, &CSS_LANGUAGE.0) }
    }

    pub(super) unsafe extern "C" fn html(host: *const ManjaHostApiV1) -> i32 {
        unsafe { Self::activate(host, &HTML_LANGUAGE.0) }
    }
}

//! Validation helpers for C ABI descriptors crossing into the host.

use std::mem;
use std::ptr;

use wrapper::{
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

/// Reads borrowed ABI strings and arrays into owned storage.
pub(crate) struct AbiReader;

impl AbiReader {
    pub(crate) unsafe fn string(value: ManjaString, field: &str) -> Result<String, i32> {
        if value.len == 0 {
            return Ok(String::new());
        }
        if value.data.is_null() {
            let _ = field;
            return Err(ManjaStatus::INVALID_ARGUMENT);
        }
        if value.len > MAX_STRING_BYTES {
            return Err(ManjaStatus::LIMIT);
        }
        // SAFETY: the plugin owns a readable buffer of `len` bytes for the
        // duration of the call, as required by the C ABI.
        let bytes = unsafe { std::slice::from_raw_parts(value.data.cast::<u8>(), value.len) };
        std::str::from_utf8(bytes)
            .map(str::to_owned)
            .map_err(|_| ManjaStatus::INVALID_ARGUMENT)
    }

    pub(crate) unsafe fn strings(
        pointer: *const ManjaString,
        count: usize,
        field: &str,
    ) -> Result<Vec<String>, i32> {
        if count == 0 {
            return Ok(Vec::new());
        }
        if pointer.is_null() {
            let _ = field;
            return Err(ManjaStatus::INVALID_ARGUMENT);
        }
        if count > MAX_ARRAY_ITEMS {
            return Err(ManjaStatus::LIMIT);
        }
        // SAFETY: plugin supplies an array of `count` ManjaString values.
        let values = unsafe { std::slice::from_raw_parts(pointer, count) };
        let mut output = Vec::with_capacity(count);
        for value in values {
            output.push(unsafe { Self::string(*value, field)? });
        }
        Ok(output)
    }
}

/// Separate version parser for descriptor strings.
struct DescriptorVersions;

impl DescriptorVersions {
    fn valid_semver(value: &str) -> bool {
        let without_build = value.split('+').next().unwrap_or(value);
        let core = without_build.split('-').next().unwrap_or(without_build);
        let parts: Vec<&str> = core.split('.').collect();
        if parts.len() != 3 {
            return false;
        }
        if !parts
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
        {
            return false;
        }
        if let Some((_, suffix)) = without_build.split_once('-') {
            let pre = suffix.split('+').next().unwrap_or(suffix);
            if pre.is_empty()
                || !pre
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'.' || byte == b'-')
            {
                return false;
            }
        }
        if let Some((_, build)) = without_build.split_once('+')
            && (build.is_empty()
                || !build
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'.' || byte == b'-'))
        {
            return false;
        }
        true
    }

    fn valid_plugin_id(value: &str) -> bool {
        PluginIds::valid(value)
    }
}

/// Validates plugin descriptors from static or dynamic sources.
pub(crate) struct PluginDescriptorValidator;

impl PluginDescriptorValidator {
    fn check_value(descriptor: &ManjaPluginDescriptorV1) -> Result<(String, String), RuntimeError> {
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

/// Validates a language descriptor and copies all borrowed data.
pub(crate) struct LanguageDescriptorReader;

impl LanguageDescriptorReader {
    pub(crate) unsafe fn read(
        pointer: *const ManjaLanguageDescriptorV1,
    ) -> Result<ValidatedLanguage, i32> {
        if pointer.is_null() {
            return Err(ManjaStatus::INVALID_ARGUMENT);
        }
        // SAFETY: descriptor pointer is valid for the callback duration.
        let struct_size = unsafe { (*pointer).struct_size };
        let expected_size = mem::size_of::<ManjaLanguageDescriptorV1>() as u32;
        if struct_size != expected_size {
            return Err(ManjaStatus::ABI_MISMATCH);
        }
        // SAFETY: safe to inspect ABI fields after exact layout check.
        let abi_major = unsafe { (*pointer).abi_major };
        let abi_minor = unsafe { (*pointer).abi_minor };
        if abi_major != PluginAbi::MAJOR || abi_minor > PluginAbi::MINOR {
            return Err(ManjaStatus::ABI_MISMATCH);
        }
        // SAFETY: full v1 descriptor layout was verified.
        let descriptor = unsafe { ptr::read(pointer) };
        let id = unsafe { AbiReader::string(descriptor.id, "language.id") }?;
        if id.is_empty() || !PluginIds::valid(&id) {
            return Err(ManjaStatus::INVALID_ARGUMENT);
        }
        let display_name =
            unsafe { AbiReader::string(descriptor.display_name, "language.display_name")? };
        if display_name.is_empty() {
            return Err(ManjaStatus::INVALID_ARGUMENT);
        }
        let extensions = unsafe {
            AbiReader::strings(
                descriptor.extensions,
                descriptor.extension_count,
                "language.extensions",
            )?
        };
        for extension in &extensions {
            if extension.is_empty() || extension.starts_with('.') || extension.contains('/') {
                return Err(ManjaStatus::INVALID_ARGUMENT);
            }
        }
        let filenames = unsafe {
            AbiReader::strings(
                descriptor.filenames,
                descriptor.filename_count,
                "language.filenames",
            )?
        };
        if filenames.iter().any(|name| name.is_empty()) {
            return Err(ManjaStatus::INVALID_ARGUMENT);
        }
        let line_comment =
            unsafe { AbiReader::string(descriptor.line_comment, "language.line_comment")? };
        let block_comment_start = unsafe {
            AbiReader::string(
                descriptor.block_comment_start,
                "language.block_comment_start",
            )?
        };
        let block_comment_end = unsafe {
            AbiReader::string(descriptor.block_comment_end, "language.block_comment_end")?
        };
        let brackets = if descriptor.bracket_count == 0 {
            Vec::new()
        } else {
            if descriptor.brackets.is_null() {
                return Err(ManjaStatus::INVALID_ARGUMENT);
            }
            if descriptor.bracket_count > MAX_ARRAY_ITEMS {
                return Err(ManjaStatus::LIMIT);
            }
            // SAFETY: plugin supplies `bracket_count` bracket entries.
            let raw = unsafe {
                std::slice::from_raw_parts(descriptor.brackets, descriptor.bracket_count)
            };
            let mut output = Vec::with_capacity(raw.len());
            for pair in raw {
                let open = unsafe { AbiReader::string(pair.open, "language.brackets.open")? };
                let close = unsafe { AbiReader::string(pair.close, "language.brackets.close")? };
                if open.is_empty() || close.is_empty() {
                    return Err(ManjaStatus::INVALID_ARGUMENT);
                }
                output.push(crate::language::BracketPairInfo { open, close });
            }
            output
        };
        let highlights_query =
            unsafe { AbiReader::string(descriptor.highlights_query, "language.highlights_query")? };
        let injections_query =
            unsafe { AbiReader::string(descriptor.injections_query, "language.injections_query")? };
        let locals_query =
            unsafe { AbiReader::string(descriptor.locals_query, "language.locals_query")? };
        let tags_query =
            unsafe { AbiReader::string(descriptor.tags_query, "language.tags_query")? };
        if !crate::GrammarAbi::supports(descriptor.grammar_abi_version) {
            return Err(ManjaStatus::ABI_MISMATCH);
        }
        let Some(get_grammar) = descriptor.get_grammar else {
            return Err(ManjaStatus::INVALID_ARGUMENT);
        };
        // SAFETY: plugin contract guarantees this function returns a borrowed
        // tree-sitter TSLanguage pointer and does not unwind.
        let grammar = unsafe { get_grammar() };
        if grammar.is_null() {
            return Err(ManjaStatus::INVALID_ARGUMENT);
        }
        Ok(ValidatedLanguage {
            info: crate::language::LanguageInfo {
                id,
                display_name,
                extensions,
                filenames,
                line_comment,
                block_comment_start,
                block_comment_end,
                brackets,
                highlights_query,
                injections_query,
                locals_query,
                tags_query,
                grammar_abi_version: descriptor.grammar_abi_version,
            },
            get_grammar: Some(get_grammar),
        })
    }
}

/// Validated language metadata plus grammar callback.
pub(crate) struct ValidatedLanguage {
    pub(crate) info: crate::language::LanguageInfo,
    pub(crate) get_grammar: Option<unsafe extern "C" fn() -> *const std::ffi::c_void>,
}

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

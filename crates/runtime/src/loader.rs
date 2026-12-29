//! Generic loading, validation, and copying for C ABI plugin descriptors.

use std::mem;
use std::path::Path;
use std::ptr;

use abi::{
    ManjaLanguageDescriptorV1, ManjaPluginDescriptorFn, ManjaPluginDescriptorV1, ManjaStatus,
    ManjaString, ManjaSyntaxServiceV1, PluginAbi,
};
use libloading::Library;

use crate::consts::{MAX_ARRAY_ITEMS, MAX_STRING_BYTES};
use crate::error::RuntimeError;
use crate::manifest::PluginIds;
use crate::types::{CopiedPluginDescriptor, ValidatedLanguage};

/// Describes an ABI descriptor struct accepted by [`PluginLoader::read`].
pub(crate) trait AbiDescriptor: Copy + Sized {
    /// Host-owned result produced after validation and copying.
    type Output;
    /// Error returned for malformed descriptors.
    type Error;

    /// Reads the common ABI header prefix from a non-null descriptor pointer.
    ///
    /// # Safety
    /// `pointer` must point to a live, aligned descriptor of at least this
    /// struct's header prefix.
    unsafe fn header(pointer: *const Self) -> (u32, u32, u32);

    /// Error for a null descriptor pointer.
    fn null_error() -> Self::Error;

    /// Error for a mismatched struct size.
    fn size_error(expected: u32, actual: u32) -> Self::Error;

    /// Error for an unsupported ABI major/minor version.
    fn abi_error(actual_major: u32, actual_minor: u32) -> Self::Error;

    /// Validates fields and copies borrowed data into owned storage.
    fn validate(value: Self) -> Result<Self::Output, Self::Error>;
}

/// Single loader/validator for dynamic plugins and all ABI descriptors.
pub(crate) struct PluginLoader {
    _library: Library,
    descriptor: CopiedPluginDescriptor,
}

#[cfg(test)]
#[path = "../tests/loader.rs"]
mod tests;

impl PluginLoader {
    /// Loads a dynamic plugin library, resolves its descriptor entry point,
    /// validates the plugin descriptor, and keeps the library owned.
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
        // local `library` remains alive through validation.
        let descriptor = unsafe { Self::read::<ManjaPluginDescriptorV1>(descriptor_pointer) }?;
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
        descriptor.destroy();
        drop(_library);
    }

    /// Returns the validated plugin descriptor owned by this loader.
    pub(crate) fn descriptor(&self) -> &CopiedPluginDescriptor {
        &self.descriptor
    }

    /// Validates the common ABI header, copies a descriptor, and validates its
    /// typed payload.
    ///
    /// # Safety
    /// `pointer` must be null or point to a readable ABI descriptor value that
    /// remains valid for the duration of this call.
    pub(crate) unsafe fn read<T>(pointer: *const T) -> Result<T::Output, T::Error>
    where
        T: AbiDescriptor,
    {
        if pointer.is_null() {
            return Err(T::null_error());
        }
        // SAFETY: caller guarantees a non-null readable descriptor pointer.
        let (struct_size, abi_major, abi_minor) = unsafe { T::header(pointer) };
        let expected_size = mem::size_of::<T>() as u32;
        if struct_size != expected_size {
            return Err(T::size_error(expected_size, struct_size));
        }
        if abi_major != PluginAbi::MAJOR || abi_minor > PluginAbi::MINOR {
            return Err(T::abi_error(abi_major, abi_minor));
        }
        // SAFETY: exact size and ABI version were verified before copying.
        let value = unsafe { ptr::read(pointer) };
        T::validate(value)
    }

    /// Copies a borrowed ABI string into owned UTF-8 storage.
    ///
    /// # Safety
    /// `value` must describe a valid readable buffer for its declared length.
    pub(crate) unsafe fn string(value: ManjaString) -> Result<String, i32> {
        if value.len == 0 {
            return Ok(String::new());
        }
        if value.data.is_null() {
            return Err(ManjaStatus::INVALID_ARGUMENT);
        }
        if value.len > MAX_STRING_BYTES {
            return Err(ManjaStatus::LIMIT);
        }
        // SAFETY: plugin owns a readable buffer of `len` bytes for this call.
        let bytes = unsafe { std::slice::from_raw_parts(value.data.cast::<u8>(), value.len) };
        std::str::from_utf8(bytes)
            .map(str::to_owned)
            .map_err(|_| ManjaStatus::INVALID_ARGUMENT)
    }

    /// Copies a borrowed ABI string array into owned UTF-8 strings.
    ///
    /// # Safety
    /// `pointer`/`count` must describe a valid readable array for this call.
    pub(crate) unsafe fn strings(
        pointer: *const ManjaString,
        count: usize,
    ) -> Result<Vec<String>, i32> {
        if count == 0 {
            return Ok(Vec::new());
        }
        if pointer.is_null() {
            return Err(ManjaStatus::INVALID_ARGUMENT);
        }
        if count > MAX_ARRAY_ITEMS {
            return Err(ManjaStatus::LIMIT);
        }
        // SAFETY: plugin supplies an array of `count` ManjaString values.
        let values = unsafe { std::slice::from_raw_parts(pointer, count) };
        let mut output = Vec::with_capacity(count);
        for value in values {
            output.push(unsafe { Self::string(*value) }?);
        }
        Ok(output)
    }

    pub(crate) fn valid_plugin_id(value: &str) -> bool {
        PluginIds::valid(value)
    }

    pub(crate) fn valid_semver(value: &str) -> bool {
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

    fn copy_plugin_descriptor(
        descriptor: ManjaPluginDescriptorV1,
    ) -> Result<CopiedPluginDescriptor, RuntimeError> {
        // SAFETY: descriptor fields are borrowed for this call.
        let id = unsafe { Self::string(descriptor.plugin_id) }.map_err(|status| {
            RuntimeError::invalid_descriptor(
                None,
                "plugin_id",
                format!("invalid UTF-8 or pointer (status {status})"),
            )
        })?;
        if !Self::valid_plugin_id(&id) {
            return Err(RuntimeError::invalid_descriptor(
                None,
                "plugin_id",
                format!("invalid plugin id {id:?}"),
            ));
        }
        // SAFETY: descriptor fields are borrowed for this call.
        let version = unsafe { Self::string(descriptor.version) }.map_err(|status| {
            RuntimeError::invalid_descriptor(
                Some(&id),
                "version",
                format!("invalid UTF-8 or pointer (status {status})"),
            )
        })?;
        if !Self::valid_semver(&version) {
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
        Ok(CopiedPluginDescriptor::new(descriptor, id, version))
    }

    fn copy_language_descriptor(
        descriptor: ManjaLanguageDescriptorV1,
    ) -> Result<ValidatedLanguage, i32> {
        // SAFETY: descriptor fields are borrowed for this call.
        let id = unsafe { Self::string(descriptor.id) }?;
        if id.is_empty() || !Self::valid_plugin_id(&id) {
            return Err(ManjaStatus::INVALID_ARGUMENT);
        }
        // SAFETY: descriptor fields are borrowed for this call.
        let display_name = unsafe { Self::string(descriptor.display_name) }?;
        if display_name.is_empty() {
            return Err(ManjaStatus::INVALID_ARGUMENT);
        }
        // SAFETY: descriptor arrays are borrowed for this call.
        let extensions =
            unsafe { Self::strings(descriptor.extensions, descriptor.extension_count) }?;
        for extension in &extensions {
            if extension.is_empty() || extension.starts_with('.') || extension.contains('/') {
                return Err(ManjaStatus::INVALID_ARGUMENT);
            }
        }
        // SAFETY: descriptor arrays are borrowed for this call.
        let filenames = unsafe { Self::strings(descriptor.filenames, descriptor.filename_count) }?;
        if filenames.iter().any(|name| name.is_empty()) {
            return Err(ManjaStatus::INVALID_ARGUMENT);
        }
        // SAFETY: descriptor fields are borrowed for this call.
        let line_comment = unsafe { Self::string(descriptor.line_comment) }?;
        // SAFETY: descriptor fields are borrowed for this call.
        let block_comment_start = unsafe { Self::string(descriptor.block_comment_start) }?;
        // SAFETY: descriptor fields are borrowed for this call.
        let block_comment_end = unsafe { Self::string(descriptor.block_comment_end) }?;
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
                // SAFETY: bracket fields are borrowed for this call.
                let open = unsafe { Self::string(pair.open) }?;
                // SAFETY: bracket fields are borrowed for this call.
                let close = unsafe { Self::string(pair.close) }?;
                if open.is_empty() || close.is_empty() {
                    return Err(ManjaStatus::INVALID_ARGUMENT);
                }
                output.push(crate::language::BracketPairInfo { open, close });
            }
            output
        };
        // SAFETY: descriptor fields are borrowed for this call.
        let highlights_query = unsafe { Self::string(descriptor.highlights_query) }?;
        // SAFETY: descriptor fields are borrowed for this call.
        let injections_query = unsafe { Self::string(descriptor.injections_query) }?;
        // SAFETY: descriptor fields are borrowed for this call.
        let locals_query = unsafe { Self::string(descriptor.locals_query) }?;
        // SAFETY: descriptor fields are borrowed for this call.
        let tags_query = unsafe { Self::string(descriptor.tags_query) }?;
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
        Ok(ValidatedLanguage::new(
            crate::language::LanguageInfo {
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
            Some(get_grammar),
        ))
    }

    fn copy_syntax_service(service: ManjaSyntaxServiceV1) -> Result<ManjaSyntaxServiceV1, i32> {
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

impl AbiDescriptor for ManjaPluginDescriptorV1 {
    type Output = CopiedPluginDescriptor;
    type Error = RuntimeError;

    unsafe fn header(pointer: *const Self) -> (u32, u32, u32) {
        // SAFETY: caller guarantees a live readable descriptor header.
        let value = unsafe { &*pointer };
        (value.struct_size, value.abi_major, value.abi_minor)
    }

    fn null_error() -> RuntimeError {
        RuntimeError::invalid_descriptor(None, "descriptor", "descriptor pointer must not be null")
    }

    fn size_error(expected: u32, actual: u32) -> RuntimeError {
        RuntimeError::abi_mismatch(
            "plugin descriptor struct_size",
            expected.to_string(),
            actual.to_string(),
        )
    }

    fn abi_error(actual_major: u32, actual_minor: u32) -> RuntimeError {
        if actual_major != PluginAbi::MAJOR {
            RuntimeError::abi_mismatch(
                "plugin descriptor abi_major",
                PluginAbi::MAJOR.to_string(),
                actual_major.to_string(),
            )
        } else {
            RuntimeError::abi_mismatch(
                "plugin descriptor abi_minor",
                PluginAbi::MINOR.to_string(),
                actual_minor.to_string(),
            )
        }
    }

    fn validate(value: Self) -> Result<CopiedPluginDescriptor, RuntimeError> {
        PluginLoader::copy_plugin_descriptor(value)
    }
}

impl AbiDescriptor for ManjaLanguageDescriptorV1 {
    type Output = ValidatedLanguage;
    type Error = i32;

    unsafe fn header(pointer: *const Self) -> (u32, u32, u32) {
        // SAFETY: caller guarantees a live readable descriptor header.
        let value = unsafe { &*pointer };
        (value.struct_size, value.abi_major, value.abi_minor)
    }

    fn null_error() -> i32 {
        ManjaStatus::INVALID_ARGUMENT
    }

    fn size_error(_expected: u32, _actual: u32) -> i32 {
        ManjaStatus::ABI_MISMATCH
    }

    fn abi_error(_actual_major: u32, _actual_minor: u32) -> i32 {
        ManjaStatus::ABI_MISMATCH
    }

    fn validate(value: Self) -> Result<ValidatedLanguage, i32> {
        PluginLoader::copy_language_descriptor(value)
    }
}

impl AbiDescriptor for ManjaSyntaxServiceV1 {
    type Output = ManjaSyntaxServiceV1;
    type Error = i32;

    unsafe fn header(pointer: *const Self) -> (u32, u32, u32) {
        // SAFETY: caller guarantees a live readable descriptor header.
        let value = unsafe { &*pointer };
        (value.struct_size, value.abi_major, value.abi_minor)
    }

    fn null_error() -> i32 {
        ManjaStatus::INVALID_ARGUMENT
    }

    fn size_error(_expected: u32, _actual: u32) -> i32 {
        ManjaStatus::ABI_MISMATCH
    }

    fn abi_error(_actual_major: u32, _actual_minor: u32) -> i32 {
        ManjaStatus::ABI_MISMATCH
    }

    fn validate(value: Self) -> Result<ManjaSyntaxServiceV1, i32> {
        PluginLoader::copy_syntax_service(value)
    }
}

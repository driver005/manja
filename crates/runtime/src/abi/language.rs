use super::*;

use crate::consts::MAX_ARRAY_ITEMS;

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

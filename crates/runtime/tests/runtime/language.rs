use super::*;

pub(super) struct LanguagePlugin;

impl LanguagePlugin {
    pub(super) unsafe extern "C" fn activate(host: *const ManjaHostApiV1) -> i32 {
        if host.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        let api = unsafe { &*host };
        let Some(log) = api.log else {
            return ManjaStatus::INVALID_ARGUMENT;
        };
        let Some(find_language) = api.find_language else {
            return ManjaStatus::INVALID_ARGUMENT;
        };
        let mut id = b"alpha".to_vec();
        let mut display = b"Alpha Language".to_vec();
        let mut extension_one = b"alp".to_vec();
        let mut extension_two = b"alpha".to_vec();
        let mut filename = b"AlphaFile".to_vec();
        let mut line_comment = b"#".to_vec();
        let mut block_start = b"<!--".to_vec();
        let mut block_end = b"-->".to_vec();
        let mut highlights = b"(identifier) @variable".to_vec();
        let mut extensions = [
            ManjaString {
                data: extension_one.as_ptr().cast::<c_char>(),
                len: extension_one.len(),
            },
            ManjaString {
                data: extension_two.as_ptr().cast::<c_char>(),
                len: extension_two.len(),
            },
        ];
        let filenames = [ManjaString {
            data: filename.as_ptr().cast::<c_char>(),
            len: filename.len(),
        }];
        let brackets = [ManjaBracketPairV1 {
            open: ManjaString {
                data: block_start.as_ptr().cast::<c_char>(),
                len: block_start.len(),
            },
            close: ManjaString {
                data: block_end.as_ptr().cast::<c_char>(),
                len: block_end.len(),
            },
        }];
        let mut descriptor = ManjaLanguageDescriptorV1::empty();
        descriptor.id = ManjaString {
            data: id.as_ptr().cast::<c_char>(),
            len: id.len(),
        };
        descriptor.display_name = ManjaString {
            data: display.as_ptr().cast::<c_char>(),
            len: display.len(),
        };
        descriptor.extensions = extensions.as_mut_ptr();
        descriptor.extension_count = extensions.len();
        descriptor.filenames = filenames.as_ptr();
        descriptor.filename_count = filenames.len();
        descriptor.line_comment = ManjaString {
            data: line_comment.as_ptr().cast::<c_char>(),
            len: line_comment.len(),
        };
        descriptor.block_comment_start = ManjaString {
            data: block_start.as_ptr().cast::<c_char>(),
            len: block_start.len(),
        };
        descriptor.block_comment_end = ManjaString {
            data: block_end.as_ptr().cast::<c_char>(),
            len: block_end.len(),
        };
        descriptor.brackets = brackets.as_ptr();
        descriptor.bracket_count = brackets.len();
        descriptor.highlights_query = ManjaString {
            data: highlights.as_ptr().cast::<c_char>(),
            len: highlights.len(),
        };
        descriptor.grammar_abi_version = 14;
        descriptor.get_grammar = Some(TestGrammar::get);
        let status = unsafe { TestPlugins::register_language(api, &descriptor) };
        if status != ManjaStatus::OK {
            return status;
        }
        id.fill(b'X');
        display.fill(b'X');
        extension_one.fill(b'X');
        extension_two.fill(b'X');
        filename.fill(b'X');
        line_comment.fill(b'X');
        block_start.fill(b'X');
        block_end.fill(b'X');
        highlights.fill(b'X');

        let mut found: *const ManjaLanguageDescriptorV1 = ptr::null();
        let status =
            unsafe { find_language(api.host, ManjaString::from_text("alpha"), &mut found) };
        if status != ManjaStatus::OK || found.is_null() {
            return ManjaStatus::PLUGIN;
        }
        let found_id = unsafe { (*found).id.as_bytes() };
        if found_id != b"alpha" {
            return ManjaStatus::PLUGIN;
        }

        let mut beta_extensions = [ManjaString::empty()];
        let beta_descriptor = TestPlugins::base_language_descriptor(
            b"beta",
            b"Beta Language",
            b"bet",
            &mut beta_extensions,
        );
        let status = unsafe { TestPlugins::register_language(api, &beta_descriptor) };
        if status != ManjaStatus::OK {
            return status;
        }
        unsafe {
            log(
                api.host,
                2,
                ManjaString::from_text("language plugin active"),
            );
        }
        ManjaStatus::OK
    }

    pub(super) unsafe extern "C" fn deactivate() -> i32 {
        ManjaStatus::OK
    }
}

use super::*;


pub(super) struct RustFixture;

impl RustFixture {
    pub(super) unsafe extern "C" fn get_grammar() -> *const c_void {
        &GRAMMAR_MARKER as *const u8 as *const c_void
    }

    pub(super) unsafe extern "C" fn activate(host: *const ManjaHostApiV1) -> i32 {
        if host.is_null() {
            return -1;
        }
        let api = unsafe { &*host };
        let Some(log) = api.log else {
            return -1;
        };
        let Some(register_language) = api.register_language else {
            return -1;
        };
        let Some(find_language) = api.find_language else {
            return -1;
        };
        let Some(document_length) = api.document_length else {
            return -1;
        };
        let Some(document_read) = api.document_read else {
            return -1;
        };
        if api.register_document_service.is_none() {
            return -1;
        }
        unsafe {
            log(
                api.host,
                1,
                ManjaString::from_bytes(b"rust fixture activate"),
            );
        }
        let language = ManjaLanguageDescriptorV1 {
            struct_size: mem::size_of::<ManjaLanguageDescriptorV1>() as u32,
            abi_major: 1,
            abi_minor: 1,
            id: ManjaString::from_bytes(b"rust_fixture"),
            display_name: ManjaString::from_bytes(b"Rust Fixture"),
            extensions: EXTENSIONS.as_ptr(),
            extension_count: EXTENSIONS.len(),
            filenames: FILENAMES.as_ptr(),
            filename_count: FILENAMES.len(),
            line_comment: ManjaString::from_bytes(b"//"),
            block_comment_start: ManjaString::from_bytes(b"/*"),
            block_comment_end: ManjaString::from_bytes(b"*/"),
            brackets: BRACKETS.as_ptr(),
            bracket_count: BRACKETS.len(),
            highlights_query: ManjaString::from_bytes(b"(identifier) @variable.rust"),
            injections_query: ManjaString::from_bytes(b""),
            locals_query: ManjaString::from_bytes(b""),
            tags_query: ManjaString::from_bytes(b""),
            grammar_abi_version: 15,
            get_grammar: Some(Self::get_grammar),
        };
        let status = unsafe { register_language(api.host, &language) };
        if status != 0 {
            return status;
        }
        let mut found: *const ManjaLanguageDescriptorV1 = ptr::null();
        let status = unsafe {
            find_language(
                api.host,
                ManjaString::from_bytes(b"rust_fixture"),
                &mut found,
            )
        };
        if status != 0 || found.is_null() {
            return -8;
        }
        let mut length = 0_u64;
        let status = unsafe { document_length(api.host, 99, 4, &mut length) };
        if status != 0 || length != 5 {
            unsafe {
                log(
                    api.host,
                    2,
                    ManjaString::from_bytes(b"rust fixture document length failed"),
                );
            }
            return -9;
        }
        let mut buffer = [0_u8; 16];
        let mut written = 0_usize;
        let status = unsafe {
            document_read(
                api.host,
                99,
                4,
                0,
                buffer.as_mut_ptr(),
                buffer.len(),
                &mut written,
            )
        };
        if status != 0 || written != 5 || &buffer[..5] != b"hello" {
            unsafe {
                log(
                    api.host,
                    2,
                    ManjaString::from_bytes(b"rust fixture document read failed"),
                );
            }
            return -9;
        }
        unsafe {
            log(
                api.host,
                1,
                ManjaString::from_bytes(b"rust fixture document read ok"),
            );
        }
        0
    }

    pub(super) unsafe extern "C" fn deactivate() -> i32 {
        0
    }
}

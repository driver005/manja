use super::*;

pub(super) struct RustFixture;

impl RustFixture {
    pub(super) unsafe extern "C" fn get_grammar() -> *const c_void {
        &GRAMMAR_MARKER as *const u8 as *const c_void
    }

    pub(super) unsafe extern "C" fn language_descriptor(
        _instance: *mut c_void,
        out_language: *mut *const ManjaLanguageDescriptorV1,
    ) -> i32 {
        if out_language.is_null() {
            return -1;
        }
        // SAFETY: out_language was checked non-null and the descriptor is static.
        unsafe { out_language.write(&LANGUAGE_DESCRIPTOR) };
        0
    }

    pub(super) unsafe extern "C" fn activate(host: *const ManjaHostApiV1) -> i32 {
        if host.is_null() {
            return -1;
        }
        let api = unsafe { &*host };
        let Some(log) = api.log else {
            return -1;
        };
        let Some(register_language_service) = api.register_language_service else {
            return -1;
        };
        let Some(document_length) = api.document_length else {
            return -1;
        };
        let Some(document_read) = api.document_read else {
            return -1;
        };
        if api.register_document_service.is_none() || api.register_syntax_service.is_none() {
            return -1;
        }
        unsafe {
            log(
                api.host,
                1,
                ManjaString::from_bytes(b"rust fixture activate"),
            );
        }
        let language_service = ManjaLanguageServiceV1 {
            struct_size: mem::size_of::<ManjaLanguageServiceV1>() as u32,
            abi_major: 1,
            abi_minor: 1,
            instance: ptr::null_mut(),
            descriptor: Some(Self::language_descriptor),
        };
        let status = unsafe { register_language_service(api.host, &language_service) };
        if status != 0 {
            return status;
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

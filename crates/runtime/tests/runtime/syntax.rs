use super::*;

pub(super) struct FakeSyntax;

impl FakeSyntax {
    pub(super) fn service() -> ManjaSyntaxServiceV1 {
        ManjaSyntaxServiceV1 {
            struct_size: std::mem::size_of::<ManjaSyntaxServiceV1>() as u32,
            abi_major: PluginAbi::MAJOR,
            abi_minor: PluginAbi::MINOR,
            instance: ptr::null_mut(),
            create_session: Some(Self::create_session),
            apply_edit: Some(Self::apply_edit),
            highlight: Some(Self::highlight),
            destroy_session: Some(Self::destroy_session),
        }
    }

    pub(super) unsafe extern "C" fn create_session(
        _instance: *mut c_void,
        host: *const ManjaHostApiV1,
        language_id: ManjaString,
        document: u64,
        version: u64,
        out_session: *mut ManjaSyntaxSession,
    ) -> i32 {
        if host.is_null() || out_session.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        let api = unsafe { &*host };
        let Some(document_length) = api.document_length else {
            return ManjaStatus::INVALID_ARGUMENT;
        };
        let mut length = 0_u64;
        let status = unsafe { document_length(api.host, document, version, &mut length) };
        if status != ManjaStatus::OK {
            return status;
        }
        if language_id.as_bytes() != b"fake" {
            return ManjaStatus::NOT_FOUND;
        }
        let session = Box::new(FakeSession {
            document,
            version,
            length,
            host,
        });
        let raw = Box::into_raw(session) as usize as u64;
        unsafe { out_session.write(raw) };
        ManjaStatus::OK
    }

    pub(super) unsafe extern "C" fn apply_edit(
        _instance: *mut c_void,
        handle: ManjaSyntaxSession,
        document: u64,
        delta: *const ManjaEditDeltaV1,
    ) -> i32 {
        if handle == 0 || delta.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        let session = unsafe { &mut *(handle as usize as *mut FakeSession) };
        let delta = unsafe { &*delta };
        if session.document != document {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        if delta.old_end_byte < delta.start_byte || delta.new_end_byte < delta.start_byte {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        let removed = delta.old_end_byte - delta.start_byte;
        let added = delta.new_end_byte - delta.start_byte;
        if removed > session.length {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        session.length = session.length - removed + added;
        session.version = delta.version;
        ManjaStatus::OK
    }

    pub(super) unsafe extern "C" fn highlight(
        _instance: *mut c_void,
        handle: ManjaSyntaxSession,
        document: u64,
        version: u64,
        range: abi::ManjaByteRange,
        sink: *const ManjaHighlightSinkV1,
    ) -> i32 {
        if handle == 0 || sink.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        let session = unsafe { &mut *(handle as usize as *mut FakeSession) };
        let sink = unsafe { &*sink };
        let Some(emit) = sink.emit else {
            return ManjaStatus::INVALID_ARGUMENT;
        };
        if session.document != document || session.version != version {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        if range.start > range.end || range.end > session.length {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        let Some(api) = (unsafe { session.host.as_ref() }) else {
            return ManjaStatus::INVALID_STATE;
        };
        let Some(document_read) = api.document_read else {
            return ManjaStatus::INVALID_STATE;
        };
        let want = (range.end - range.start).min(32) as usize;
        let mut buffer = [0_u8; 32];
        let mut written = 0_usize;
        let status = unsafe {
            document_read(
                api.host,
                document,
                version,
                range.start,
                buffer.as_mut_ptr(),
                want,
                &mut written,
            )
        };
        if status != ManjaStatus::OK {
            return status;
        }
        if range.start == range.end {
            return unsafe { emit(sink.user_data, ptr::null(), 0, ptr::null(), 0) };
        }
        let span = ManjaHighlightSpanV1 {
            start_byte: range.start,
            end_byte: range.start + 1,
            highlight_id: 0,
            flags: 0,
        };
        let names = [ManjaString::from_text("keyword")];
        unsafe { emit(sink.user_data, &span, 1, names.as_ptr(), 1) }
    }

    pub(super) unsafe extern "C" fn destroy_session(
        _instance: *mut c_void,
        handle: ManjaSyntaxSession,
    ) {
        if handle != 0 {
            let raw = handle as usize as *mut FakeSession;
            unsafe { drop(Box::from_raw(raw)) };
        }
    }

    pub(super) unsafe extern "C" fn activate(host: *const ManjaHostApiV1) -> i32 {
        if host.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        let api = unsafe { &*host };
        let Some(register_service) = api.register_syntax_service else {
            return ManjaStatus::INVALID_ARGUMENT;
        };
        let mut extensions = [ManjaString::empty()];
        let descriptor = TestPlugins::base_language_descriptor(
            b"fake",
            b"Fake Syntax",
            b"fake",
            &mut extensions,
        );
        let status = unsafe { TestPlugins::register_language(api, &descriptor) };
        if status != ManjaStatus::OK {
            return status;
        }
        let service = Self::service();
        unsafe { register_service(api.host, &service) }
    }

    pub(super) unsafe extern "C" fn deactivate() -> i32 {
        ManjaStatus::OK
    }
}

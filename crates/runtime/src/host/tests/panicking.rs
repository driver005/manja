use super::*;

pub(super) struct PanickingHandler {
    pub(super) _marker: u8,
}

impl HostHandler for PanickingHandler {
    fn log(&self, _level: i32, _message: ManjaString) {
        panic!("test handler log panic");
    }

    fn register_language(&self, _language: *const ManjaLanguageDescriptorV1) -> i32 {
        panic!("test handler register_language panic");
    }

    fn register_syntax_service(&self, _service: *const ManjaSyntaxServiceV1) -> i32 {
        panic!("test handler register_syntax_service panic");
    }

    fn find_language(
        &self,
        _language_id: ManjaString,
        _out_language: *mut *const ManjaLanguageDescriptorV1,
    ) -> i32 {
        panic!("test handler find_language panic");
    }

    fn document_length(&self, _document: u64, _version: u64, _out_length: *mut u64) -> i32 {
        panic!("test handler document_length panic");
    }

    fn document_read(
        &self,
        _document: u64,
        _version: u64,
        _offset: u64,
        _buffer: *mut u8,
        _capacity: usize,
        _out_written: *mut usize,
    ) -> i32 {
        panic!("test handler document_read panic");
    }
}

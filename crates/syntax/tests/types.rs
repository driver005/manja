#![allow(dead_code)]

use std::collections::HashMap;

use abi::ManjaSyntaxServiceV1;

use super::fixture::LanguageFixture;

pub(super) struct MockState {
    pub(super) languages: HashMap<String, Box<LanguageFixture>>,
    pub(super) documents: HashMap<u64, HashMap<u64, Vec<u8>>>,
    pub(super) registered_service: Option<ManjaSyntaxServiceV1>,
    pub(super) find_calls: HashMap<String, usize>,
    pub(super) register_service_status: Option<i32>,
    pub(super) find_language_status: Option<i32>,
    pub(super) find_language_null: bool,
    pub(super) document_length_status: Option<i32>,
    pub(super) document_length_override: Option<u64>,
    pub(super) document_read_status: Option<i32>,
    pub(super) document_read_chunk: Option<usize>,
    pub(super) document_read_zero: bool,
}

impl MockState {
    pub(super) fn new(languages: HashMap<String, Box<LanguageFixture>>) -> Self {
        Self {
            languages,
            documents: HashMap::new(),
            registered_service: None,
            find_calls: HashMap::new(),
            register_service_status: None,
            find_language_status: None,
            find_language_null: false,
            document_length_status: None,
            document_length_override: None,
            document_read_status: None,
            document_read_chunk: None,
            document_read_zero: false,
        }
    }
}

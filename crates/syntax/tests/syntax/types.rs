use super::*;

pub(super) struct MockState {
    pub(super) languages: HashMap<String, Box<LanguageFixture>>,
    pub(super) documents: HashMap<u64, HashMap<u64, Vec<u8>>>,
    pub(super) registered_service: Option<ManjaSyntaxServiceV1>,
}

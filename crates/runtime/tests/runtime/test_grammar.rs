use super::*;

pub(super) struct TestGrammar;

impl TestGrammar {
    pub(super) unsafe extern "C" fn get() -> *const c_void {
        &GRAMMAR_MARKER as *const u8 as *const c_void
    }
}

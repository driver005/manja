use std::ffi::c_void;

/// C ABI `get_grammar` callback for the pinned official grammar crate.
pub(crate) struct GrammarCallbacks;

impl GrammarCallbacks {
    pub(crate) unsafe extern "C" fn grammar() -> *const c_void {
        let grammar = tree_sitter_javascript::LANGUAGE.into_raw();
        unsafe { grammar() }.cast()
    }
}

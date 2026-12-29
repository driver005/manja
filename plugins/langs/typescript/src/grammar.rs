use std::ffi::c_void;

/// C ABI `get_grammar` callback for the pinned official grammar crate.
pub(crate) struct GrammarCallbacks;

impl GrammarCallbacks {
    /// Creates a stateless grammar callback value.
    #[allow(dead_code)]
    pub(crate) const fn new() -> Self {
        Self
    }

    /// Releases this stateless grammar callback value.
    #[allow(dead_code)]
    pub(crate) const fn destroy(self) {}

    pub(crate) unsafe extern "C" fn grammar() -> *const c_void {
        let grammar = tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into_raw();
        unsafe { grammar() }.cast()
    }
}

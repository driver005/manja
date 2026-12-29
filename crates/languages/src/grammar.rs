use std::ffi::c_void;

/// C ABI `get_grammar` callbacks for the official grammar crates.
pub(crate) struct GrammarCallbacks;

impl GrammarCallbacks {
    pub(crate) unsafe extern "C" fn rust() -> *const c_void {
        let grammar = tree_sitter_rust::LANGUAGE.into_raw();
        unsafe { grammar() }.cast()
    }

    pub(crate) unsafe extern "C" fn json() -> *const c_void {
        let grammar = tree_sitter_json::LANGUAGE.into_raw();
        unsafe { grammar() }.cast()
    }

    pub(crate) unsafe extern "C" fn markdown() -> *const c_void {
        let grammar = tree_sitter_md::LANGUAGE.into_raw();
        unsafe { grammar() }.cast()
    }

    pub(crate) unsafe extern "C" fn markdown_inline() -> *const c_void {
        let grammar = tree_sitter_md::INLINE_LANGUAGE.into_raw();
        unsafe { grammar() }.cast()
    }

    pub(crate) unsafe extern "C" fn toml() -> *const c_void {
        let grammar = tree_sitter_toml_ng::LANGUAGE.into_raw();
        unsafe { grammar() }.cast()
    }

    pub(crate) unsafe extern "C" fn typescript() -> *const c_void {
        let grammar = tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into_raw();
        unsafe { grammar() }.cast()
    }

    pub(crate) unsafe extern "C" fn tsx() -> *const c_void {
        let grammar = tree_sitter_typescript::LANGUAGE_TSX.into_raw();
        unsafe { grammar() }.cast()
    }

    pub(crate) unsafe extern "C" fn python() -> *const c_void {
        let grammar = tree_sitter_python::LANGUAGE.into_raw();
        unsafe { grammar() }.cast()
    }

    pub(crate) unsafe extern "C" fn yaml() -> *const c_void {
        let grammar = tree_sitter_yaml::LANGUAGE.into_raw();
        unsafe { grammar() }.cast()
    }

    pub(crate) unsafe extern "C" fn bash() -> *const c_void {
        let grammar = tree_sitter_bash::LANGUAGE.into_raw();
        unsafe { grammar() }.cast()
    }

    pub(crate) unsafe extern "C" fn javascript() -> *const c_void {
        let grammar = tree_sitter_javascript::LANGUAGE.into_raw();
        unsafe { grammar() }.cast()
    }

    pub(crate) unsafe extern "C" fn css() -> *const c_void {
        let grammar = tree_sitter_css::LANGUAGE.into_raw();
        unsafe { grammar() }.cast()
    }

    pub(crate) unsafe extern "C" fn html() -> *const c_void {
        let grammar = tree_sitter_html::LANGUAGE.into_raw();
        unsafe { grammar() }.cast()
    }
}

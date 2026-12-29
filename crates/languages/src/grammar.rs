use std::ffi::c_void;

/// C ABI `get_grammar` callbacks for the official grammar crates.
pub(crate) struct GrammarCallbacks;

impl GrammarCallbacks {
    pub(crate) const RUST: unsafe extern "C" fn() -> *const c_void = Self::rust;
    pub(crate) const JSON: unsafe extern "C" fn() -> *const c_void = Self::json;
    pub(crate) const MARKDOWN: unsafe extern "C" fn() -> *const c_void = Self::markdown;
    pub(crate) const MARKDOWN_INLINE: unsafe extern "C" fn() -> *const c_void =
        Self::markdown_inline;
    pub(crate) const TOML: unsafe extern "C" fn() -> *const c_void = Self::toml;
    pub(crate) const TYPESCRIPT: unsafe extern "C" fn() -> *const c_void = Self::typescript;
    pub(crate) const TSX: unsafe extern "C" fn() -> *const c_void = Self::tsx;
    pub(crate) const PYTHON: unsafe extern "C" fn() -> *const c_void = Self::python;
    pub(crate) const YAML: unsafe extern "C" fn() -> *const c_void = Self::yaml;
    pub(crate) const BASH: unsafe extern "C" fn() -> *const c_void = Self::bash;
    pub(crate) const JAVASCRIPT: unsafe extern "C" fn() -> *const c_void = Self::javascript;
    pub(crate) const CSS: unsafe extern "C" fn() -> *const c_void = Self::css;
    pub(crate) const HTML: unsafe extern "C" fn() -> *const c_void = Self::html;

    unsafe extern "C" fn rust() -> *const c_void {
        let grammar = tree_sitter_rust::LANGUAGE.into_raw();
        unsafe { grammar() }.cast()
    }

    unsafe extern "C" fn json() -> *const c_void {
        let grammar = tree_sitter_json::LANGUAGE.into_raw();
        unsafe { grammar() }.cast()
    }

    unsafe extern "C" fn markdown() -> *const c_void {
        let grammar = tree_sitter_md::LANGUAGE.into_raw();
        unsafe { grammar() }.cast()
    }

    unsafe extern "C" fn markdown_inline() -> *const c_void {
        let grammar = tree_sitter_md::INLINE_LANGUAGE.into_raw();
        unsafe { grammar() }.cast()
    }

    unsafe extern "C" fn toml() -> *const c_void {
        let grammar = tree_sitter_toml_ng::LANGUAGE.into_raw();
        unsafe { grammar() }.cast()
    }

    unsafe extern "C" fn typescript() -> *const c_void {
        let grammar = tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into_raw();
        unsafe { grammar() }.cast()
    }

    unsafe extern "C" fn tsx() -> *const c_void {
        let grammar = tree_sitter_typescript::LANGUAGE_TSX.into_raw();
        unsafe { grammar() }.cast()
    }

    unsafe extern "C" fn python() -> *const c_void {
        let grammar = tree_sitter_python::LANGUAGE.into_raw();
        unsafe { grammar() }.cast()
    }

    unsafe extern "C" fn yaml() -> *const c_void {
        let grammar = tree_sitter_yaml::LANGUAGE.into_raw();
        unsafe { grammar() }.cast()
    }

    unsafe extern "C" fn bash() -> *const c_void {
        let grammar = tree_sitter_bash::LANGUAGE.into_raw();
        unsafe { grammar() }.cast()
    }

    unsafe extern "C" fn javascript() -> *const c_void {
        let grammar = tree_sitter_javascript::LANGUAGE.into_raw();
        unsafe { grammar() }.cast()
    }

    unsafe extern "C" fn css() -> *const c_void {
        let grammar = tree_sitter_css::LANGUAGE.into_raw();
        unsafe { grammar() }.cast()
    }

    unsafe extern "C" fn html() -> *const c_void {
        let grammar = tree_sitter_html::LANGUAGE.into_raw();
        unsafe { grammar() }.cast()
    }
}

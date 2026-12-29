/// Validated language metadata plus grammar callback.
pub(crate) struct ValidatedLanguage {
    pub(crate) info: crate::language::LanguageInfo,
    pub(crate) get_grammar: Option<unsafe extern "C" fn() -> *const std::ffi::c_void>,
}

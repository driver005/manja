#![allow(dead_code)]

use std::ffi::c_void;

use abi::{ManjaLanguageDescriptorV1, ManjaString, PluginAbi};

pub(super) struct LanguageFixture {
    pub(super) descriptor: ManjaLanguageDescriptorV1,
    pub(super) id: String,
    pub(super) _display_name: String,
    pub(super) _highlights: String,
    pub(super) _injections: String,
    pub(super) _locals: String,
    pub(super) _tags: String,
}

impl LanguageFixture {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        id: &str,
        highlights: &str,
        injections: &str,
        locals: &str,
        tags: &str,
        grammar: Option<unsafe extern "C" fn() -> *const c_void>,
    ) -> Self {
        let id = id.to_owned();
        let display_name = id.clone();
        let highlights = highlights.to_owned();
        let injections = injections.to_owned();
        let locals = locals.to_owned();
        let tags = tags.to_owned();
        let mut descriptor = ManjaLanguageDescriptorV1::empty();
        descriptor.id = ManjaString::from_text(&id);
        descriptor.display_name = ManjaString::from_text(&display_name);
        descriptor.highlights_query = ManjaString::from_text(&highlights);
        descriptor.injections_query = ManjaString::from_text(&injections);
        descriptor.locals_query = ManjaString::from_text(&locals);
        descriptor.tags_query = ManjaString::from_text(&tags);
        descriptor.grammar_abi_version = PluginAbi::GRAMMAR_ABI_VERSION;
        descriptor.get_grammar = grammar;
        Self {
            descriptor,
            id,
            _display_name: display_name,
            _highlights: highlights,
            _injections: injections,
            _locals: locals,
            _tags: tags,
        }
    }

    pub(super) fn rust() -> Self {
        Self::new(
            "rust",
            tree_sitter_rust::HIGHLIGHTS_QUERY,
            tree_sitter_rust::INJECTIONS_QUERY,
            "",
            tree_sitter_rust::TAGS_QUERY,
            Some(Self::rust_grammar),
        )
    }

    pub(super) fn json() -> Self {
        Self::new(
            "json",
            tree_sitter_json::HIGHLIGHTS_QUERY,
            "",
            "",
            "",
            Some(Self::json_grammar),
        )
    }

    pub(super) fn markdown() -> Self {
        Self::new(
            "markdown",
            tree_sitter_md::HIGHLIGHT_QUERY_BLOCK,
            tree_sitter_md::INJECTION_QUERY_BLOCK,
            "",
            "",
            Some(Self::markdown_grammar),
        )
    }

    pub(super) fn with_grammar_abi(mut self, abi: u32) -> Self {
        self.descriptor.grammar_abi_version = abi;
        self
    }

    pub(super) fn with_struct_size(mut self, size: u32) -> Self {
        self.descriptor.struct_size = size;
        self
    }

    pub(super) fn with_descriptor_abi_major(mut self, major: u32) -> Self {
        self.descriptor.abi_major = major;
        self
    }

    pub(super) fn with_null_grammar(mut self) -> Self {
        self.descriptor.get_grammar = Some(Self::null_grammar);
        self
    }

    pub(super) fn with_invalid_id_bytes(mut self) -> Self {
        self.descriptor.id = ManjaString::from_bytes(&[0xff]);
        self
    }

    pub(super) fn with_invalid_utf8_highlights(mut self) -> Self {
        self.descriptor.highlights_query = ManjaString::from_bytes(&[0xff]);
        self
    }

    pub(super) fn with_query_text(
        mut self,
        highlights: &str,
        injections: &str,
        locals: &str,
        tags: &str,
    ) -> Self {
        self._highlights = highlights.to_owned();
        self._injections = injections.to_owned();
        self._locals = locals.to_owned();
        self._tags = tags.to_owned();
        self.descriptor.highlights_query = ManjaString::from_text(&self._highlights);
        self.descriptor.injections_query = ManjaString::from_text(&self._injections);
        self.descriptor.locals_query = ManjaString::from_text(&self._locals);
        self.descriptor.tags_query = ManjaString::from_text(&self._tags);
        self
    }

    pub(super) unsafe extern "C" fn rust_grammar() -> *const c_void {
        let grammar = tree_sitter_rust::LANGUAGE.into_raw();
        // SAFETY: official grammar function returns a static language pointer.
        unsafe { grammar() }.cast::<c_void>()
    }

    pub(super) unsafe extern "C" fn json_grammar() -> *const c_void {
        let grammar = tree_sitter_json::LANGUAGE.into_raw();
        // SAFETY: official grammar function returns a static language pointer.
        unsafe { grammar() }.cast::<c_void>()
    }

    pub(super) unsafe extern "C" fn markdown_grammar() -> *const c_void {
        let grammar = tree_sitter_md::LANGUAGE.into_raw();
        // SAFETY: official grammar function returns a static language pointer.
        unsafe { grammar() }.cast::<c_void>()
    }

    pub(super) unsafe extern "C" fn null_grammar() -> *const c_void {
        std::ptr::null()
    }
}

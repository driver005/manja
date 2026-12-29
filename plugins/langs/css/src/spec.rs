use std::ffi::c_void;

use abi::{ManjaBracketPairV1, ManjaLanguageDescriptorV1, ManjaString, PluginAbi};

use crate::factory::DescriptorFactory;
use crate::types::QuerySet;

pub(crate) struct LanguageSpec {
    pub(crate) id: &'static str,
    pub(crate) display_name: &'static str,
    pub(crate) extensions: &'static [ManjaString],
    pub(crate) filenames: &'static [ManjaString],
    pub(crate) line_comment: Option<&'static str>,
    pub(crate) block_comment: Option<(&'static str, &'static str)>,
    pub(crate) brackets: &'static [ManjaBracketPairV1],
    pub(crate) queries: QuerySet,
    pub(crate) get_grammar: unsafe extern "C" fn() -> *const c_void,
}

impl LanguageSpec {
    /// Creates language metadata used to build the static ABI descriptor.
    #[allow(clippy::too_many_arguments)]
    pub(crate) const fn new(
        id: &'static str,
        display_name: &'static str,
        extensions: &'static [ManjaString],
        filenames: &'static [ManjaString],
        line_comment: Option<&'static str>,
        block_comment: Option<(&'static str, &'static str)>,
        brackets: &'static [ManjaBracketPairV1],
        queries: QuerySet,
        get_grammar: unsafe extern "C" fn() -> *const c_void,
    ) -> Self {
        Self {
            id,
            display_name,
            extensions,
            filenames,
            line_comment,
            block_comment,
            brackets,
            queries,
            get_grammar,
        }
    }

    /// Releases this value wrapper.
    #[allow(dead_code)]
    pub(crate) const fn destroy(self) {}

    pub(crate) const fn into_descriptor(self) -> ManjaLanguageDescriptorV1 {
        let mut descriptor = ManjaLanguageDescriptorV1::empty();
        descriptor.id = DescriptorFactory::text(self.id);
        descriptor.display_name = DescriptorFactory::text(self.display_name);
        descriptor.extensions = DescriptorFactory::array_pointer(self.extensions);
        descriptor.extension_count = self.extensions.len();
        descriptor.filenames = DescriptorFactory::array_pointer(self.filenames);
        descriptor.filename_count = self.filenames.len();
        descriptor.line_comment = DescriptorFactory::optional_text(self.line_comment);
        let (block_start, block_end) = match self.block_comment {
            Some((start, end)) => (DescriptorFactory::text(start), DescriptorFactory::text(end)),
            None => (ManjaString::empty(), ManjaString::empty()),
        };
        descriptor.block_comment_start = block_start;
        descriptor.block_comment_end = block_end;
        descriptor.brackets = DescriptorFactory::array_pointer(self.brackets);
        descriptor.bracket_count = self.brackets.len();
        descriptor.highlights_query = DescriptorFactory::query_text(self.queries.highlights);
        descriptor.injections_query = DescriptorFactory::query_text(self.queries.injections);
        descriptor.locals_query = DescriptorFactory::query_text(self.queries.locals);
        descriptor.tags_query = DescriptorFactory::query_text(self.queries.tags);
        descriptor.grammar_abi_version = PluginAbi::GRAMMAR_ABI_VERSION;
        descriptor.get_grammar = Some(self.get_grammar);
        descriptor
    }
}

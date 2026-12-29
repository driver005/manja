use super::*;

pub(super) struct LanguageSpec {
    pub(super) id: &'static str,
    pub(super) display_name: &'static str,
    pub(super) extensions: &'static [ManjaString],
    pub(super) filenames: &'static [ManjaString],
    pub(super) line_comment: Option<&'static str>,
    pub(super) block_comment: Option<(&'static str, &'static str)>,
    pub(super) brackets: &'static [ManjaBracketPairV1],
    pub(super) queries: QuerySet,
    pub(super) get_grammar: unsafe extern "C" fn() -> *const c_void,
}

impl LanguageSpec {
    pub(super) const fn into_descriptor(self) -> ManjaLanguageDescriptorV1 {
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

use super::*;

pub(super) struct TestPlugins;

impl TestPlugins {
    pub(super) fn descriptor(
        id: &'static str,
        version: &'static str,
        activate: Option<unsafe extern "C" fn(*const ManjaHostApiV1) -> i32>,
        deactivate: Option<unsafe extern "C" fn() -> i32>,
    ) -> ManjaPluginDescriptorV1 {
        ManjaPluginDescriptorV1 {
            struct_size: std::mem::size_of::<ManjaPluginDescriptorV1>() as u32,
            abi_major: PluginAbi::MAJOR,
            abi_minor: PluginAbi::MINOR,
            plugin_id: ManjaString::from_text(id),
            version: ManjaString::from_text(version),
            activate,
            deactivate,
        }
    }

    pub(super) fn base_language_descriptor(
        id: &'static [u8],
        display: &'static [u8],
        extension: &'static [u8],
        extensions: &mut [ManjaString; 1],
    ) -> ManjaLanguageDescriptorV1 {
        extensions[0] = ManjaString::from_bytes(extension);
        let mut descriptor = ManjaLanguageDescriptorV1::empty();
        descriptor.id = ManjaString::from_bytes(id);
        descriptor.display_name = ManjaString::from_bytes(display);
        descriptor.extensions = extensions.as_ptr();
        descriptor.extension_count = extensions.len();
        descriptor.line_comment = ManjaString::from_bytes(b"//");
        descriptor.block_comment_start = ManjaString::from_bytes(b"/*");
        descriptor.block_comment_end = ManjaString::from_bytes(b"*/");
        descriptor.highlights_query = ManjaString::from_bytes(b"(identifier) @variable");
        descriptor.grammar_abi_version = PluginAbi::GRAMMAR_ABI_VERSION;
        descriptor.get_grammar = Some(TestGrammar::get);
        descriptor
    }

    pub(super) unsafe fn register_language(
        api: &ManjaHostApiV1,
        descriptor: &ManjaLanguageDescriptorV1,
    ) -> i32 {
        let Some(register) = api.register_language else {
            return ManjaStatus::INVALID_ARGUMENT;
        };
        unsafe { register(api.host, descriptor) }
    }
}

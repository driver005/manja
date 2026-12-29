use super::*;

/// Host-owned language descriptor with stable inner pointers.
///
/// The owned storage fields never move or mutate after construction. The
/// `descriptor` field points at them and is returned to plugins by
/// `find_language`; boxes are kept alive in the registry (or retired storage
/// on cleanup) for the lifetime of the runtime.
pub(crate) struct StoredLanguage {
    pub(crate) owner: String,
    pub(crate) info: LanguageInfo,
    pub(super) extension_views: Vec<ManjaString>,
    pub(super) filename_views: Vec<ManjaString>,
    pub(super) bracket_views: Vec<ManjaBracketPairV1>,
    pub(crate) descriptor: ManjaLanguageDescriptorV1,
}

unsafe impl Send for StoredLanguage {}

unsafe impl Sync for StoredLanguage {}

impl StoredLanguage {
    pub(crate) unsafe fn from_ffi(
        owner: &str,
        pointer: *const ManjaLanguageDescriptorV1,
    ) -> Result<Box<Self>, i32> {
        let validated = unsafe { PluginLoader::read::<ManjaLanguageDescriptorV1>(pointer) }?;
        Self::from_validated(owner, validated)
    }

    pub(super) fn from_validated(
        owner: &str,
        validated: ValidatedLanguage,
    ) -> Result<Box<Self>, i32> {
        Self::new(owner, validated)
    }

    /// Builds stable host-owned descriptor storage from validated metadata.
    pub(crate) fn new(owner: &str, validated: ValidatedLanguage) -> Result<Box<Self>, i32> {
        let ValidatedLanguage { info, get_grammar } = validated;
        let extension_views = info
            .extensions
            .iter()
            .map(|value| ManjaString::from_text(value))
            .collect();
        let filename_views = info
            .filenames
            .iter()
            .map(|value| ManjaString::from_text(value))
            .collect();
        let bracket_views = info
            .brackets
            .iter()
            .map(|pair| ManjaBracketPairV1 {
                open: ManjaString::from_text(&pair.open),
                close: ManjaString::from_text(&pair.close),
            })
            .collect();
        let mut stored = Box::new(Self {
            owner: owner.to_owned(),
            info,
            extension_views,
            filename_views,
            bracket_views,
            descriptor: ManjaLanguageDescriptorV1::empty(),
        });
        let descriptor = ManjaLanguageDescriptorV1 {
            struct_size: mem::size_of::<ManjaLanguageDescriptorV1>() as u32,
            abi_major: PluginAbi::MAJOR,
            abi_minor: PluginAbi::MINOR,
            id: ManjaString::from_text(&stored.info.id),
            display_name: ManjaString::from_text(&stored.info.display_name),
            extensions: if stored.extension_views.is_empty() {
                ptr::null()
            } else {
                stored.extension_views.as_ptr()
            },
            extension_count: stored.extension_views.len(),
            filenames: if stored.filename_views.is_empty() {
                ptr::null()
            } else {
                stored.filename_views.as_ptr()
            },
            filename_count: stored.filename_views.len(),
            line_comment: ManjaString::from_text(&stored.info.line_comment),
            block_comment_start: ManjaString::from_text(&stored.info.block_comment_start),
            block_comment_end: ManjaString::from_text(&stored.info.block_comment_end),
            brackets: if stored.bracket_views.is_empty() {
                ptr::null()
            } else {
                stored.bracket_views.as_ptr()
            },
            bracket_count: stored.bracket_views.len(),
            highlights_query: ManjaString::from_text(&stored.info.highlights_query),
            injections_query: ManjaString::from_text(&stored.info.injections_query),
            locals_query: ManjaString::from_text(&stored.info.locals_query),
            tags_query: ManjaString::from_text(&stored.info.tags_query),
            grammar_abi_version: stored.info.grammar_abi_version,
            get_grammar,
        };
        stored.descriptor = descriptor;
        Ok(stored)
    }

    pub(crate) fn descriptor_pointer(&self) -> *const ManjaLanguageDescriptorV1 {
        &self.descriptor
    }

    /// Consumes the stored descriptor and releases its owned metadata.
    #[allow(dead_code)]
    pub(crate) fn destroy(self) {
        let Self {
            owner,
            info,
            extension_views,
            filename_views,
            bracket_views,
            descriptor,
        } = self;
        let _ = descriptor;
        drop(bracket_views);
        drop(filename_views);
        drop(extension_views);
        info.destroy();
        drop(owner);
    }
}

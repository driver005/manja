//! Host-owned language registry with stable C descriptor pointers.

use std::collections::HashMap;
use std::mem;
use std::path::Path;
use std::ptr;

use wrapper::{ManjaBracketPairV1, ManjaLanguageDescriptorV1, ManjaString, PluginAbi};

use crate::abi::{LanguageDescriptorReader, ValidatedLanguage};

/// One bracket pair in a language description.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BracketPairInfo {
    pub open: String,
    pub close: String,
}

/// Safe, owned language metadata snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LanguageInfo {
    pub id: String,
    pub display_name: String,
    pub extensions: Vec<String>,
    pub filenames: Vec<String>,
    pub line_comment: String,
    pub block_comment_start: String,
    pub block_comment_end: String,
    pub brackets: Vec<BracketPairInfo>,
    pub highlights_query: String,
    pub injections_query: String,
    pub locals_query: String,
    pub tags_query: String,
    pub grammar_abi_version: u32,
}

/// Host-owned language descriptor with stable inner pointers.
///
/// The owned storage fields never move or mutate after construction. The
/// `descriptor` field points at them and is returned to plugins by
/// `find_language`; boxes are kept alive in the registry (or retired storage
/// on cleanup) for the lifetime of the runtime.
pub(crate) struct StoredLanguage {
    pub(crate) owner: String,
    pub(crate) info: LanguageInfo,
    extension_views: Vec<ManjaString>,
    filename_views: Vec<ManjaString>,
    bracket_views: Vec<ManjaBracketPairV1>,
    pub(crate) descriptor: ManjaLanguageDescriptorV1,
}

// SAFETY: every pointer inside StoredLanguage points into immutable,
// host-owned allocations kept alive with the struct; descriptor is immutable
// after construction. Access to the registry is synchronized by RwLock.
unsafe impl Send for StoredLanguage {}
unsafe impl Sync for StoredLanguage {}

impl StoredLanguage {
    pub(crate) unsafe fn from_ffi(
        owner: &str,
        pointer: *const ManjaLanguageDescriptorV1,
    ) -> Result<Box<Self>, i32> {
        let validated = unsafe { LanguageDescriptorReader::read(pointer) }?;
        Self::from_validated(owner, validated)
    }

    fn from_validated(owner: &str, validated: ValidatedLanguage) -> Result<Box<Self>, i32> {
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
}

/// Language registry ordered by registration.
#[derive(Default)]
pub(crate) struct LanguageRegistry {
    entries: HashMap<String, Box<StoredLanguage>>,
    order: Vec<String>,
}

impl LanguageRegistry {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn register(&mut self, language: Box<StoredLanguage>) -> Result<(), i32> {
        let id = language.info.id.clone();
        if self.entries.contains_key(&id) {
            return Err(wrapper::ManjaStatus::ALREADY_EXISTS);
        }
        self.order.push(id.clone());
        self.entries.insert(id, language);
        Ok(())
    }

    pub(crate) fn get(&self, id: &str) -> Option<&StoredLanguage> {
        self.entries.get(id).map(Box::as_ref)
    }

    pub(crate) fn entries_in_order(&self) -> impl Iterator<Item = &StoredLanguage> {
        self.order
            .iter()
            .filter_map(|id| self.entries.get(id).map(Box::as_ref))
    }

    pub(crate) fn infos(&self) -> Vec<LanguageInfo> {
        self.entries_in_order()
            .map(|entry| entry.info.clone())
            .collect()
    }

    pub(crate) fn find_by_extension(&self, extension: &str) -> Option<&StoredLanguage> {
        let wanted = extension.strip_prefix('.').unwrap_or(extension);
        if wanted.is_empty() {
            return None;
        }
        self.entries_in_order().find(|entry| {
            entry
                .info
                .extensions
                .iter()
                .any(|candidate| candidate.eq_ignore_ascii_case(wanted))
        })
    }

    pub(crate) fn find_by_path(&self, path: &Path) -> Option<&StoredLanguage> {
        let file_name = path.file_name().and_then(|name| name.to_str());
        if let Some(file_name) = file_name
            && let Some(found) = self
                .entries_in_order()
                .find(|entry| entry.info.filenames.iter().any(|name| name == file_name))
        {
            return Some(found);
        }
        let extension = path.extension().and_then(|extension| extension.to_str())?;
        self.find_by_extension(extension)
    }

    #[allow(clippy::vec_box)]
    pub(crate) fn remove_owner(&mut self, owner: &str) -> Vec<Box<StoredLanguage>> {
        let mut removed = Vec::new();
        let mut keep_order = Vec::with_capacity(self.order.len());
        for id in self.order.drain(..) {
            let belongs = self
                .entries
                .get(&id)
                .is_some_and(|entry| entry.owner == owner);
            if belongs {
                if let Some(entry) = self.entries.remove(&id) {
                    removed.push(entry);
                }
            } else {
                keep_order.push(id);
            }
        }
        self.order = keep_order;
        removed
    }

    #[allow(clippy::vec_box)]
    pub(crate) fn drain_all(&mut self) -> Vec<Box<StoredLanguage>> {
        let mut removed = Vec::with_capacity(self.entries.len());
        for id in self.order.drain(..) {
            if let Some(entry) = self.entries.remove(&id) {
                removed.push(entry);
            }
        }
        removed
    }
}

use super::*;

/// Language registry ordered by registration.
#[derive(Default)]
pub(crate) struct LanguageRegistry {
    pub(super) entries: HashMap<String, Box<StoredLanguage>>,
    pub(super) order: Vec<String>,
}

impl LanguageRegistry {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn register(&mut self, language: Box<StoredLanguage>) -> Result<(), i32> {
        let id = language.info.id.clone();
        if self.entries.contains_key(&id) {
            return Err(abi::ManjaStatus::ALREADY_EXISTS);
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

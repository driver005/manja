use std::collections::{HashMap, HashSet};
use std::path::Path;

use abi::ManjaStatus;

use super::{LanguageInfo, LanguageSlot};

/// Language registry using uniform slot storage ordered by registration.
pub(crate) struct LanguageRegistry {
    #[allow(clippy::vec_box)]
    pub(super) slots: Vec<Box<LanguageSlot>>,
    pub(super) active: HashMap<String, usize>,
    pub(super) by_plugin: HashMap<String, Vec<usize>>,
    pub(super) order: Vec<usize>,
}

impl LanguageRegistry {
    pub(crate) fn new() -> Self {
        Self {
            slots: Vec::new(),
            active: HashMap::new(),
            by_plugin: HashMap::new(),
            order: Vec::new(),
        }
    }

    /// Consumes the registry and releases all stored descriptors.
    #[allow(dead_code)]
    pub(crate) fn destroy(mut self) {
        self.active.clear();
        self.by_plugin.clear();
        self.order.clear();
        for slot in self.slots.drain(..) {
            (*slot).destroy();
        }
    }

    pub(crate) fn register(&mut self, slot: Box<LanguageSlot>, plugin_id: &str) -> Result<(), i32> {
        let id = slot.info.id.clone();
        if self.active.contains_key(&id) {
            return Err(ManjaStatus::ALREADY_EXISTS);
        }
        let index = self.slots.len();
        self.slots.push(slot);
        self.active.insert(id, index);
        self.order.push(index);
        self.by_plugin
            .entry(plugin_id.to_owned())
            .or_default()
            .push(index);
        Ok(())
    }

    pub(crate) fn get(&self, id: &str) -> Option<&LanguageSlot> {
        let index = *self.active.get(id)?;
        self.slots.get(index).map(Box::as_ref)
    }

    pub(crate) fn entries_in_order(&self) -> impl Iterator<Item = &LanguageSlot> {
        self.order
            .iter()
            .filter_map(|index| self.slots.get(*index).map(Box::as_ref))
    }

    pub(crate) fn infos(&self) -> Vec<LanguageInfo> {
        self.entries_in_order()
            .map(|slot| slot.info.clone())
            .collect()
    }

    pub(crate) fn find_by_extension(&self, extension: &str) -> Option<&LanguageSlot> {
        let wanted = extension.strip_prefix('.').unwrap_or(extension);
        if wanted.is_empty() {
            return None;
        }
        self.entries_in_order().find(|slot| {
            slot.info
                .extensions
                .iter()
                .any(|candidate| candidate.eq_ignore_ascii_case(wanted))
        })
    }

    pub(crate) fn find_by_path(&self, path: &Path) -> Option<&LanguageSlot> {
        let file_name = path.file_name().and_then(|name| name.to_str());
        if let Some(file_name) = file_name
            && let Some(found) = self
                .entries_in_order()
                .find(|slot| slot.info.filenames.iter().any(|name| name == file_name))
        {
            return Some(found);
        }
        let extension = path.extension().and_then(|extension| extension.to_str())?;
        self.find_by_extension(extension)
    }

    pub(crate) fn retire_owner(&mut self, owner: &str) {
        let Some(indices) = self.by_plugin.remove(owner) else {
            return;
        };
        let retired: HashSet<usize> = indices.iter().copied().collect();
        for index in indices {
            if let Some(slot) = self.slots.get(index) {
                let id = &slot.info.id;
                if self.active.get(id) == Some(&index) {
                    self.active.remove(id);
                }
            }
        }
        self.order.retain(|index| !retired.contains(index));
    }

    pub(crate) fn retire_all(&mut self) {
        self.active.clear();
        self.by_plugin.clear();
        self.order.clear();
    }
}

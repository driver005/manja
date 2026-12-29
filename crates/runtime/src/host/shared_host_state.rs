use super::*;

/// Shared host storage accessed by callbacks from any thread.
pub(crate) struct SharedHostState {
    pub(super) languages: RwLock<LanguageRegistry>,
    #[allow(clippy::vec_box)]
    pub(super) retired_languages: Mutex<Vec<Box<StoredLanguage>>>,
    pub(super) syntax_service: RwLock<Option<Arc<ServiceEntry>>>,
    pub(super) provider: RwLock<ProviderSlot>,
    pub(super) logs: Mutex<Vec<LogEntry>>,
}

impl SharedHostState {
    pub(crate) fn new(documents: Arc<InMemoryDocumentProvider>) -> Self {
        Self {
            languages: RwLock::new(LanguageRegistry::new()),
            retired_languages: Mutex::new(Vec::new()),
            syntax_service: RwLock::new(None),
            provider: RwLock::new(ProviderSlot::InMemory(documents)),
            logs: Mutex::new(Vec::new()),
        }
    }

    pub(crate) fn set_document_provider(&self, provider: Arc<dyn DocumentProvider>) {
        let mut guard = self
            .provider
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *guard = ProviderSlot::Custom(provider);
    }

    pub(crate) fn ensure_in_memory(
        &self,
        expected: &Arc<InMemoryDocumentProvider>,
    ) -> Result<(), i32> {
        let guard = self
            .provider
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if guard.is_same_in_memory(expected) {
            Ok(())
        } else {
            Err(ManjaStatus::INVALID_STATE)
        }
    }

    pub(crate) fn provider(&self) -> Arc<dyn DocumentProvider> {
        let guard = self
            .provider
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.provider()
    }

    pub(crate) fn languages(&self) -> Vec<LanguageInfo> {
        let guard = self
            .languages
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.infos()
    }

    pub(crate) fn language_by_id(&self, id: &str) -> Option<LanguageInfo> {
        let guard = self
            .languages
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.get(id).map(|entry| entry.info.clone())
    }

    pub(crate) fn language_by_path(&self, path: &std::path::Path) -> Option<LanguageInfo> {
        let guard = self
            .languages
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.find_by_path(path).map(|entry| entry.info.clone())
    }

    pub(crate) fn language_by_extension(&self, extension: &str) -> Option<LanguageInfo> {
        let guard = self
            .languages
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard
            .find_by_extension(extension)
            .map(|entry| entry.info.clone())
    }

    pub(crate) fn logs(&self) -> Vec<LogEntry> {
        let guard = self
            .logs
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.clone()
    }

    pub(crate) fn clear_logs(&self) {
        let mut guard = self
            .logs
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.clear();
    }

    pub(crate) fn syntax_service(&self) -> Option<Arc<ServiceEntry>> {
        let guard = self
            .syntax_service
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.clone()
    }

    pub(crate) fn cleanup_plugin(&self, plugin_id: &str) {
        let removed = {
            let mut languages = self
                .languages
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            languages.remove_owner(plugin_id)
        };
        if !removed.is_empty() {
            let mut retired = self
                .retired_languages
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            retired.extend(removed);
        }
        let removed_service = {
            let mut guard = self
                .syntax_service
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let matches = guard
                .as_ref()
                .is_some_and(|entry| entry.plugin_id == plugin_id);
            if matches { guard.take() } else { None }
        };
        if let Some(service) = removed_service {
            service.active.store(false, Ordering::Release);
        }
    }

    pub(crate) fn clear_registrations(&self) {
        let removed = {
            let mut languages = self
                .languages
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            languages.drain_all()
        };
        if !removed.is_empty() {
            let mut retired = self
                .retired_languages
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            retired.extend(removed);
        }
        let removed_service = {
            let mut guard = self
                .syntax_service
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            guard.take()
        };
        if let Some(service) = removed_service {
            service.active.store(false, Ordering::Release);
        }
    }
}

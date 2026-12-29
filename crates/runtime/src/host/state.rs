use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, RwLock};

use crate::language::{LanguageInfo, LanguageRegistry};

use super::{DocumentServiceEntry, LogEntry, ServiceEntry};

/// Shared host storage accessed by callbacks from any thread.
pub(crate) struct SharedHostState {
    pub(super) languages: RwLock<LanguageRegistry>,
    pub(super) syntax_service: RwLock<Option<Arc<ServiceEntry>>>,
    pub(super) document_service: RwLock<Option<Arc<DocumentServiceEntry>>>,
    pub(super) logs: Mutex<Vec<LogEntry>>,
}

impl SharedHostState {
    pub(crate) fn new() -> Self {
        Self {
            languages: RwLock::new(LanguageRegistry::new()),
            syntax_service: RwLock::new(None),
            document_service: RwLock::new(None),
            logs: Mutex::new(Vec::new()),
        }
    }

    /// Consumes the shared state and releases registrations and logs.
    #[allow(dead_code)]
    pub(crate) fn destroy(self) {
        self.clear_registrations();
        self.clear_logs();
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

    pub(crate) fn document_service(&self) -> Option<Arc<DocumentServiceEntry>> {
        let guard = self
            .document_service
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.clone()
    }

    pub(crate) fn cleanup_plugin(&self, plugin_id: &str) {
        {
            let mut languages = self
                .languages
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            languages.retire_owner(plugin_id);
        }
        let removed_document_service = {
            let mut guard = self
                .document_service
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let matches = guard
                .as_ref()
                .is_some_and(|entry| entry.plugin_id == plugin_id);
            if matches { guard.take() } else { None }
        };
        if let Some(entry) = removed_document_service {
            entry.deactivate();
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
        {
            let mut languages = self
                .languages
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            languages.retire_all();
        }
        let removed_document_service = {
            let mut guard = self
                .document_service
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            guard.take()
        };
        if let Some(entry) = removed_document_service {
            entry.deactivate();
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

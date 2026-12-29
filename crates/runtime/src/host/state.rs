use std::any::TypeId;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, RwLock};

use abi::{ManjaHostApiV1, ManjaStatus, ServiceVtable};

use crate::types::PluginService;

use super::{HostContext, LogEntry, ServiceEntry};

/// Shared host storage accessed by callbacks from any thread.
pub(crate) struct SharedHostState {
    pub(super) services: RwLock<HashMap<TypeId, Vec<Arc<ServiceEntry>>>>,
    pub(super) logs: Mutex<Vec<LogEntry>>,
}

impl SharedHostState {
    pub(crate) fn new() -> Self {
        Self {
            services: RwLock::new(HashMap::new()),
            logs: Mutex::new(Vec::new()),
        }
    }

    /// Consumes the shared state and releases registrations and logs.
    #[allow(dead_code)]
    pub(crate) fn destroy(self) {
        self.clear_registrations();
        self.clear_logs();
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

    /// Registers one service vtable keyed by its Rust type.
    pub(crate) fn register_service<S: ServiceVtable + 'static>(
        &self,
        plugin_id: String,
        host_context: Arc<HostContext>,
        host_api: ManjaHostApiV1,
        vtable: S,
    ) -> Result<(), i32> {
        let type_id = TypeId::of::<S>();
        let mut services = self
            .services
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let entries = services.entry(type_id).or_default();
        if !S::MULTIPLE && entries.iter().any(|entry| entry.is_active()) {
            return Err(ManjaStatus::ALREADY_EXISTS);
        }
        entries.push(Arc::new(ServiceEntry::new(
            plugin_id,
            host_context,
            host_api,
            vtable,
        )));
        Ok(())
    }

    /// Returns the first active registered service handle for a service type.
    pub(crate) fn service<S: ServiceVtable + 'static>(&self) -> Option<PluginService<S>> {
        self.services::<S>().into_iter().next().map(|entry| {
            let source: Arc<dyn ::abi::ServiceEntrySource> = entry;
            PluginService::new(source)
        })
    }

    /// Returns all active service entries for a service type in registration order.
    pub(crate) fn services<S: ServiceVtable + 'static>(&self) -> Vec<Arc<ServiceEntry>> {
        let services = self
            .services
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        services
            .get(&TypeId::of::<S>())
            .map(|entries| {
                entries
                    .iter()
                    .filter(|entry| entry.is_active())
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    pub(crate) fn cleanup_plugin(&self, plugin_id: &str) {
        drop(self.take_entries(|entry| entry.plugin_id() == plugin_id));
    }

    pub(crate) fn clear_registrations(&self) {
        drop(self.take_entries(|_| true));
    }

    fn take_entries(&self, predicate: impl Fn(&ServiceEntry) -> bool) -> Vec<Arc<ServiceEntry>> {
        let mut services = self
            .services
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut removed = Vec::new();
        let mut empty_keys = Vec::new();
        for (type_id, entries) in services.iter_mut() {
            let mut kept = Vec::with_capacity(entries.len());
            for entry in entries.drain(..) {
                if predicate(&entry) {
                    entry.deactivate();
                    removed.push(entry);
                } else {
                    kept.push(entry);
                }
            }
            *entries = kept;
            if entries.is_empty() {
                empty_keys.push(*type_id);
            }
        }
        for key in empty_keys {
            services.remove(&key);
        }
        removed
    }
}

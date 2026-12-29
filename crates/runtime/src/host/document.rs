use std::sync::atomic::{AtomicBool, Ordering};

use abi::{DocumentService, ManjaStatus};

/// Registered document service plus its owning plugin identity.
pub(crate) struct DocumentServiceEntry {
    pub(crate) plugin_id: String,
    pub(crate) service: DocumentService,
    active: AtomicBool,
}

// SAFETY: DocumentService contains a plugin-owned instance pointer and function
// pointers that the plugin guarantees are callable from any thread; access is
// synchronized by the shared host state.
unsafe impl Send for DocumentServiceEntry {}

unsafe impl Sync for DocumentServiceEntry {}

impl DocumentServiceEntry {
    pub(crate) fn new(plugin_id: String, service: DocumentService) -> Self {
        Self {
            plugin_id,
            service,
            active: AtomicBool::new(true),
        }
    }

    /// Marks the service inactive and releases its vtable.
    #[allow(dead_code)]
    pub(crate) fn destroy(self) {
        self.deactivate();
        let Self {
            plugin_id,
            service,
            active,
        } = self;
        drop(plugin_id);
        let _ = service;
        let _ = active;
    }

    pub(crate) fn is_active(&self) -> bool {
        self.active.load(Ordering::Acquire)
    }

    pub(crate) fn deactivate(&self) {
        self.active.store(false, Ordering::Release);
    }

    pub(crate) fn length(&self, document: u64, version: u64, out_length: *mut u64) -> i32 {
        if !self.is_active() {
            return ManjaStatus::INVALID_STATE;
        }
        let Some(length) = self.service.length else {
            return ManjaStatus::INVALID_STATE;
        };
        // SAFETY: callback and instance were validated at registration; the
        // caller validated out_length and the plugin keeps the instance alive.
        let status = unsafe { length(self.service.instance, document, version, out_length) };
        Self::normalize_status(status)
    }

    pub(crate) fn read(
        &self,
        document: u64,
        version: u64,
        offset: u64,
        buffer: *mut u8,
        capacity: usize,
        out_written: *mut usize,
    ) -> i32 {
        if !self.is_active() {
            return ManjaStatus::INVALID_STATE;
        }
        let Some(read) = self.service.read else {
            return ManjaStatus::INVALID_STATE;
        };
        // SAFETY: callback and instance were validated at registration; the
        // caller validated buffer/out_written and the plugin keeps the instance
        // alive for the call.
        let status = unsafe {
            read(
                self.service.instance,
                document,
                version,
                offset,
                buffer,
                capacity,
                out_written,
            )
        };
        Self::normalize_status(status)
    }

    fn normalize_status(status: i32) -> i32 {
        if (ManjaStatus::PLUGIN..=ManjaStatus::OK).contains(&status) {
            status
        } else {
            ManjaStatus::INTERNAL
        }
    }
}

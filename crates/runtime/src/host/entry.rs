use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use abi::{ManjaHostApiV1, ManjaSyntaxServiceV1};

use super::HostContext;

/// Registered syntax service plus its stable host API.
pub(crate) struct ServiceEntry {
    pub(crate) plugin_id: String,
    pub(crate) _host_context: Arc<HostContext>,
    pub(crate) host_api: ManjaHostApiV1,
    pub(crate) vtable: ManjaSyntaxServiceV1,
    pub(crate) active: AtomicBool,
}

unsafe impl Send for ServiceEntry {}

unsafe impl Sync for ServiceEntry {}

impl ServiceEntry {
    /// Creates an active service entry.
    pub(crate) fn new(
        plugin_id: String,
        host_context: Arc<HostContext>,
        host_api: ManjaHostApiV1,
        vtable: ManjaSyntaxServiceV1,
    ) -> Self {
        Self {
            plugin_id,
            _host_context: host_context,
            host_api,
            vtable,
            active: AtomicBool::new(true),
        }
    }

    /// Marks the service inactive and releases host references.
    #[allow(dead_code)]
    pub(crate) fn destroy(self) {
        self.active.store(false, Ordering::Release);
        let Self {
            plugin_id,
            _host_context,
            host_api,
            vtable,
            active,
        } = self;
        drop(plugin_id);
        let _ = vtable;
        let _ = host_api;
        let _ = active;
        drop(_host_context);
    }

    pub(crate) fn is_active(&self) -> bool {
        self.active.load(Ordering::Acquire)
    }
}

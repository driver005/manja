use super::*;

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
    pub(crate) fn is_active(&self) -> bool {
        self.active.load(Ordering::Acquire)
    }
}

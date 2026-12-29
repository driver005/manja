use std::any::{Any, TypeId};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use abi::{ManjaHostApiV1, ServiceVtable};

use super::HostContext;

/// Registered service plus its owning plugin identity and stable host API.
pub(crate) struct ServiceEntry {
    pub(crate) plugin_id: String,
    pub(crate) _host_context: Arc<HostContext>,
    pub(crate) host_api: ManjaHostApiV1,
    vtable: Box<dyn Any>,
    seen_type: TypeId,
    data: *const (),
    active: AtomicBool,
}

// SAFETY: the erased vtable was validated at registration and owns
// plugin-provided instances/function pointers that the plugin guarantees are
// callable from any thread; access is synchronized by the shared host state.
unsafe impl Send for ServiceEntry {}

unsafe impl Sync for ServiceEntry {}

impl ServiceEntry {
    /// Creates an active service entry with a type-erased vtable.
    pub(crate) fn new<S: ServiceVtable + 'static>(
        plugin_id: String,
        host_context: Arc<HostContext>,
        host_api: ManjaHostApiV1,
        vtable: S,
    ) -> Self {
        let boxed: Box<S> = Box::new(vtable);
        let data: *const () = (&*boxed as *const S).cast::<()>();
        let erased: Box<dyn Any> = boxed;
        Self {
            plugin_id,
            _host_context: host_context,
            host_api,
            vtable: erased,
            seen_type: TypeId::of::<S>(),
            data,
            active: AtomicBool::new(true),
        }
    }

    /// Marks the service inactive and releases its vtable and host references.
    #[allow(dead_code)]
    pub(crate) fn destroy(self) {
        self.deactivate();
        let Self {
            plugin_id,
            _host_context,
            host_api,
            vtable,
            seen_type,
            data,
            active,
        } = self;
        drop(vtable);
        drop(plugin_id);
        let _ = host_api;
        let _ = seen_type;
        let _ = data;
        let _ = active;
        drop(_host_context);
    }

    /// Plugin identifier that registered the service.
    pub(crate) fn plugin_id(&self) -> &str {
        &self.plugin_id
    }

    /// Whether the owning plugin is still active.
    pub(crate) fn is_active(&self) -> bool {
        self.active.load(Ordering::Acquire)
    }

    /// Marks the service inactive.
    pub(crate) fn deactivate(&self) {
        self.active.store(false, Ordering::Release);
    }
}

impl ::abi::ServiceEntrySource for ServiceEntry {
    fn plugin_id(&self) -> &str {
        &self.plugin_id
    }

    fn is_active(&self) -> bool {
        ServiceEntry::is_active(self)
    }

    fn host_api(&self) -> *const ManjaHostApiV1 {
        &self.host_api
    }

    fn vtable_ptr(&self, type_id: TypeId) -> Option<*const ()> {
        (type_id == self.seen_type).then_some(self.data)
    }
}

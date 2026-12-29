use crate::{PluginHelloV1, PluginRootV1, Status};

unsafe extern "C" {
    /// Plugin gate symbol: every plugin shared object exports exactly one.
    ///
    /// The host passes its ABI version and layout hash; the plugin returns its
    /// root table, or null with `status` describing why the handshake failed.
    pub fn manja_plugin_root_v1(
        hello: *const PluginHelloV1,
        status: *mut Status,
    ) -> *const PluginRootV1;
}

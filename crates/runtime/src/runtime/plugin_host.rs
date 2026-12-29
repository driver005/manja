use super::*;

pub(super) struct PluginHost {
    pub(super) _context: std::sync::Arc<HostContext>,
    pub(super) api: ManjaHostApiV1,
}

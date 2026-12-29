use super::*;

pub(super) struct CoreState {
    pub(super) active_host: Option<HostBinding>,
    pub(super) sessions: HashMap<u64, Arc<Mutex<FfiSession>>>,
    pub(super) next_session: u64,
}

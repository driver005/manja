use super::*;

#[derive(Clone, Copy)]
pub(super) struct WorkerApi(pub(super) ManjaHostApiV1);

unsafe impl Send for WorkerApi {}

unsafe impl Sync for WorkerApi {}

impl WorkerApi {
    pub(super) fn api(self) -> ManjaHostApiV1 {
        self.0
    }
}

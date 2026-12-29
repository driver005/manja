use super::*;

pub(super) struct RecordingPlugin<const N: u8>;

impl<const N: u8> RecordingPlugin<N> {
    pub(super) unsafe extern "C" fn activate(_host: *const ManjaHostApiV1) -> i32 {
        ORDER_EVENTS
            .lock()
            .expect("events lock")
            .push(format!("activate-{N}"));
        ManjaStatus::OK
    }

    pub(super) unsafe extern "C" fn deactivate() -> i32 {
        ORDER_EVENTS
            .lock()
            .expect("events lock")
            .push(format!("deactivate-{N}"));
        ManjaStatus::OK
    }
}

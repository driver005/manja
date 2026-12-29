use super::*;

pub(super) struct DuplicateServicePlugin;

impl DuplicateServicePlugin {
    pub(super) unsafe extern "C" fn activate(host: *const ManjaHostApiV1) -> i32 {
        if host.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        let api = unsafe { &*host };
        let Some(register_service) = api.register_syntax_service else {
            return ManjaStatus::INVALID_ARGUMENT;
        };
        let service = FakeSyntax::service();
        let first = unsafe { register_service(api.host, &service) };
        if first != ManjaStatus::OK {
            return first;
        }
        let second = unsafe { register_service(api.host, &service) };
        DUPLICATE_SERVICE_STATUS.store(second, Ordering::SeqCst);
        ManjaStatus::OK
    }

    pub(super) unsafe extern "C" fn deactivate() -> i32 {
        ManjaStatus::OK
    }
}

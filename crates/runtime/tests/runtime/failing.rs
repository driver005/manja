use super::*;

pub(super) struct FailingPlugin;

impl FailingPlugin {
    pub(super) unsafe extern "C" fn activate(host: *const ManjaHostApiV1) -> i32 {
        if host.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        let api = unsafe { &*host };
        let mut extensions = [ManjaString::empty()];
        let descriptor =
            TestPlugins::base_language_descriptor(b"orphan", b"Orphan", b"orp", &mut extensions);
        let _ = unsafe { TestPlugins::register_language(api, &descriptor) };
        ManjaStatus::PLUGIN
    }

    pub(super) unsafe extern "C" fn deactivate() -> i32 {
        ManjaStatus::OK
    }
}

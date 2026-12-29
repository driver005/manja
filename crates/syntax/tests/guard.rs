#![allow(dead_code)]

use std::sync::{Mutex, MutexGuard};

use abi::ManjaStatus;
use syntax::SyntaxPlugin;

use super::host::MockHost;

pub(super) static FFI_LOCK: Mutex<()> = Mutex::new(());

pub(super) struct ActiveGuard<'a> {
    pub(super) _lock: MutexGuard<'a, ()>,
}

impl ActiveGuard<'static> {
    pub(super) fn acquire(host: &MockHost) -> Self {
        let lock = FFI_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let api = host.api_full();
        // SAFETY: the mock host API is valid for the duration of the call.
        let status = unsafe {
            (SyntaxPlugin::descriptor()
                .activate
                .expect("activate callback"))(&api)
        };
        assert_eq!(status, ManjaStatus::OK, "plugin activation failed");
        Self { _lock: lock }
    }
}

impl Drop for ActiveGuard<'_> {
    fn drop(&mut self) {
        // SAFETY: deactivate has no pointer arguments.
        let status = unsafe {
            (SyntaxPlugin::descriptor()
                .deactivate
                .expect("deactivate callback"))()
        };
        assert_eq!(status, ManjaStatus::OK);
    }
}

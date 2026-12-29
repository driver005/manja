use std::collections::HashMap;
use std::ffi::{c_char, c_void};
use std::mem::size_of;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use abi::{
    ManjaByteRange, ManjaEditDeltaV1, ManjaHighlightSinkV1, ManjaHighlightSpanV1, ManjaHostApiV1,
    ManjaPluginDescriptorV1, ManjaStatus, ManjaString, ManjaSyntaxSession, PluginAbi,
    SyntaxServiceGlue, SyntaxServiceHandler,
};

use crate::edit::ByteEdit;
use crate::host::{HostBinding, HostRuntimeResolver, HostText};
use crate::runtime::{LanguageRuntime, RuntimeResolver};
use crate::session::SyntaxSession;
use crate::text::TextSnapshot;

/// Static metadata and lifecycle entry points for the `syntax.tree-sitter`
/// plugin.
pub struct SyntaxPlugin;

impl SyntaxPlugin {
    /// Stable plugin identifier exported in the plugin descriptor.
    pub const ID: &'static str = "syntax.tree-sitter";

    const fn static_string(value: &'static str) -> ManjaString {
        ManjaString {
            data: value.as_ptr().cast::<c_char>(),
            len: value.len(),
        }
    }

    /// Returns the static plugin descriptor used by the exported C ABI symbol.
    #[must_use]
    pub fn descriptor() -> &'static ManjaPluginDescriptorV1 {
        &DESCRIPTOR.0
    }

    /// Validates the host API table, stores it, and registers the syntax
    /// service vtable with the host.
    unsafe extern "C" fn activate(host: *const ManjaHostApiV1) -> i32 {
        Self::guard(|| {
            // SAFETY: `host` is the host-owned API table checked by
            // `HostBinding::from_raw`.
            let binding = match unsafe { HostBinding::from_raw(host) } {
                Ok(binding) => binding,
                Err(status) => return status,
            };
            if !binding.can_register_syntax_service() {
                return ManjaStatus::INVALID_ARGUMENT;
            }
            let core = PluginCore::global();
            {
                let mut state = core.lock_state();
                if state.active_host.is_some() {
                    return ManjaStatus::ALREADY_EXISTS;
                }
                state.active_host = Some(binding);
                state.sessions.clear();
            }
            let instance = (core as *const PluginCore).cast_mut().cast::<c_void>();
            // SAFETY: `PluginCore::global` returns a static value that stays
            // live and aligned for the process lifetime; handler methods use
            // interior mutability and `PluginCore` is `Sync`.
            let service = unsafe { SyntaxServiceGlue::<PluginCore>::build(instance) };
            let status = binding.register_syntax_service(&service);
            if status != ManjaStatus::OK {
                let mut state = core.lock_state();
                state.active_host = None;
                state.sessions.clear();
                return status;
            }
            ManjaStatus::OK
        })
    }

    /// Clears all active sessions and drops the stored host binding.
    unsafe extern "C" fn deactivate() -> i32 {
        Self::guard(|| {
            let core = PluginCore::global();
            let mut state = core.lock_state();
            state.sessions.clear();
            state.active_host = None;
            ManjaStatus::OK
        })
    }

    fn guard<F: FnOnce() -> i32>(body: F) -> i32 {
        match catch_unwind(AssertUnwindSafe(body)) {
            Ok(status) => status,
            Err(_) => ManjaStatus::INTERNAL,
        }
    }
}

const PLUGIN_VERSION: &str = env!("CARGO_PKG_VERSION");

// SAFETY: the descriptor is immutable for the process lifetime and contains
// only static string pointers and C function pointers.

static DESCRIPTOR: PluginDescriptorStorage = PluginDescriptorStorage(ManjaPluginDescriptorV1 {
    struct_size: size_of::<ManjaPluginDescriptorV1>() as u32,
    abi_major: PluginAbi::MAJOR,
    abi_minor: PluginAbi::MINOR,
    plugin_id: SyntaxPlugin::static_string(SyntaxPlugin::ID),
    version: SyntaxPlugin::static_string(PLUGIN_VERSION),
    activate: Some(SyntaxPlugin::activate),
    deactivate: Some(SyntaxPlugin::deactivate),
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn non_global_handler_instance_is_rejected_without_ub() {
        let mut foreign = PluginCore {
            state: Mutex::new(CoreState {
                active_host: None,
                sessions: HashMap::new(),
                next_session: 1,
            }),
        };
        let instance = (&mut foreign as *mut PluginCore).cast::<c_void>();
        // SAFETY: `foreign` is live, aligned, and not moved for this test.
        let service = unsafe { SyntaxServiceGlue::<PluginCore>::build(instance) };
        let mut session = 99u64;
        // SAFETY: `service.instance` points to the live `foreign` core above.
        let status = unsafe {
            (service.create_session.expect("create_session callback"))(
                service.instance,
                std::ptr::null(),
                ManjaString::empty(),
                1,
                1,
                &mut session,
            )
        };
        assert_eq!(status, ManjaStatus::INVALID_ARGUMENT);
        assert_eq!(session, 0);
        let delta = ManjaEditDeltaV1 {
            version: 2,
            start_byte: 0,
            old_end_byte: 0,
            new_end_byte: 0,
        };
        // SAFETY: `service.instance` points to the live `foreign` core above.
        let status = unsafe {
            (service.apply_edit.expect("apply_edit callback"))(service.instance, 1, 1, &delta)
        };
        assert_eq!(status, ManjaStatus::INVALID_ARGUMENT);
        let sink = ManjaHighlightSinkV1 {
            struct_size: size_of::<ManjaHighlightSinkV1>() as u32,
            user_data: std::ptr::null_mut(),
            emit: None,
        };
        // SAFETY: `service.instance` points to the live `foreign` core above.
        let status = unsafe {
            (service.highlight.expect("highlight callback"))(
                service.instance,
                1,
                1,
                1,
                ManjaByteRange::new(0, 1),
                &sink,
            )
        };
        assert_eq!(status, ManjaStatus::INVALID_ARGUMENT);
        // SAFETY: `service.instance` points to the live `foreign` core above.
        unsafe {
            (service.destroy_session.expect("destroy_session callback"))(service.instance, 1);
        }
        assert!(
            foreign
                .state
                .lock()
                .expect("state lock")
                .sessions
                .is_empty()
        );
    }
}

use plugin_descriptor_storage::PluginDescriptorStorage;
mod plugin_descriptor_storage;
use plugin_core::PluginCore;
mod plugin_core;
use core_state::CoreState;
mod core_state;
use ffi_session::FfiSession;
mod ffi_session;

#[cfg(test)]
use std::collections::HashMap;
use std::ffi::{c_char, c_void};
use std::mem::size_of;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use abi::{
    ManjaByteRange, ManjaEditDeltaV1, ManjaHighlightSinkV1, ManjaHighlightSpanV1, ManjaHostApiV1,
    ManjaLanguageCatalogV1, ManjaPluginDescriptorV1, ManjaSession, ManjaStatus, ManjaString,
    PluginAbi, SyntaxServiceGlue, SyntaxServiceHandler,
};

use crate::consts::PLUGIN_VERSION;
use crate::edit::ByteEdit;
use crate::host::{HostBinding, HostRuntimeResolver, HostText};
use crate::runtime::{LanguageRuntime, RuntimeResolver};
use crate::session::SyntaxSession;
use crate::text::TextSnapshot;
use crate::types::{CoreState, PluginDescriptorStorage};
use core::PluginCore;

mod core;
pub(crate) use session::FfiSession;
mod session;

#[cfg(test)]
#[path = "../tests/plugin.rs"]
mod tests;

/// Metadata and lifecycle entry points for the `syntax.tree-sitter` plugin.
#[derive(Debug, Clone, Copy, Default)]
pub struct SyntaxPlugin;

impl SyntaxPlugin {
    /// Creates a stateless syntax plugin value.
    pub const fn new() -> Self {
        Self
    }

    /// Releases this stateless plugin wrapper.
    pub const fn destroy(self) {}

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

// SAFETY: the descriptor is immutable for the process lifetime and contains
// only static string pointers and C function pointers.

static DESCRIPTOR: PluginDescriptorStorage =
    PluginDescriptorStorage::new(ManjaPluginDescriptorV1 {
        struct_size: size_of::<ManjaPluginDescriptorV1>() as u32,
        abi_major: PluginAbi::MAJOR,
        abi_minor: PluginAbi::MINOR,
        plugin_id: SyntaxPlugin::static_string(SyntaxPlugin::ID),
        version: SyntaxPlugin::static_string(PLUGIN_VERSION),
        activate: Some(SyntaxPlugin::activate),
        deactivate: Some(SyntaxPlugin::deactivate),
    });

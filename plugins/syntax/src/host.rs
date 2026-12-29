use std::borrow::Cow;
use std::collections::HashMap;
use std::mem::size_of;
use std::ops::Range;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use abi::{ManjaHostApiV1, ManjaLanguageDescriptorV1, ManjaStatus, ManjaString, PluginAbi};

use crate::runtime::{LanguageRuntime, RuntimeResolver};
use crate::text::TextSnapshot;
use crate::types::LineColumn;

pub(crate) use text::HostText;
mod text;
pub(crate) use resolver::HostRuntimeResolver;
mod resolver;

#[cfg(test)]
#[path = "../tests/binding.rs"]
mod tests;

/// Validated, copied host API table.
#[derive(Clone, Copy)]
pub(crate) struct HostBinding {
    api: ManjaHostApiV1,
}

// SAFETY: the plugin ABI permits host callbacks from any thread; callbacks are
// responsible for their own synchronization through the opaque host pointer.
unsafe impl Send for HostBinding {}
// SAFETY: see the `Send` implementation above.
unsafe impl Sync for HostBinding {}

impl HostBinding {
    /// Wraps an already validated host API table.
    pub(crate) const fn new(api: ManjaHostApiV1) -> Self {
        Self { api }
    }

    #[allow(dead_code)]
    /// Releases this copied host binding.
    pub(crate) const fn destroy(self) {}

    /// Validates and copies a host API table from its raw ABI pointer.
    pub(crate) unsafe fn from_raw(pointer: *const ManjaHostApiV1) -> Result<Self, i32> {
        if pointer.is_null() {
            return Err(ManjaStatus::INVALID_ARGUMENT);
        }
        // Read only the leading `struct_size` field before copying the full V1
        // layout so an older/smaller host structure is rejected safely.
        // SAFETY: the caller supplies a valid pointer for the call.
        let struct_size = unsafe { std::ptr::addr_of!((*pointer).struct_size).read() };
        if struct_size < size_of::<ManjaHostApiV1>() as u32 {
            return Err(ManjaStatus::INVALID_ARGUMENT);
        }
        // SAFETY: `struct_size` guarantees the full V1 layout is present.
        let api = unsafe { *pointer };
        if api.abi_major != PluginAbi::MAJOR {
            return Err(ManjaStatus::ABI_MISMATCH);
        }
        if api.find_language.is_none()
            || api.document_length.is_none()
            || api.document_read.is_none()
        {
            return Err(ManjaStatus::INVALID_ARGUMENT);
        }
        Ok(Self::new(api))
    }

    /// Returns true when the host provided a syntax-service registration
    /// callback.
    pub(crate) fn can_register_syntax_service(&self) -> bool {
        self.api.register_syntax_service.is_some()
    }

    /// Registers the syntax service vtable with the host.
    pub(crate) fn register_syntax_service(&self, service: &abi::ManjaSyntaxServiceV1) -> i32 {
        let Some(callback) = self.api.register_syntax_service else {
            return ManjaStatus::INVALID_ARGUMENT;
        };
        // SAFETY: `host_pointer` is host-owned and the service vtable lives for
        // the duration of this call; the host contract copies the vtable.
        let status = unsafe { callback(self.api.host, service) };
        Self::normalize_status(status)
    }

    /// Resolves a language descriptor through the host.
    pub(crate) fn find_language(
        &self,
        language_id: &str,
    ) -> Result<*const ManjaLanguageDescriptorV1, i32> {
        let Some(callback) = self.api.find_language else {
            return Err(ManjaStatus::INVALID_ARGUMENT);
        };
        let mut descriptor: *const ManjaLanguageDescriptorV1 = std::ptr::null();
        // SAFETY: `host_pointer` is valid and `descriptor` is writable for the
        // duration of the call.
        let status = unsafe {
            callback(
                self.api.host,
                ManjaString::from_text(language_id),
                &mut descriptor,
            )
        };
        if status != ManjaStatus::OK {
            return Err(Self::normalize_status(status));
        }
        if descriptor.is_null() {
            return Err(ManjaStatus::NOT_FOUND);
        }
        Ok(descriptor)
    }

    /// Reads the byte length of a document version through the host.
    pub(crate) fn document_length(&self, document: u64, version: u64) -> Result<u64, i32> {
        let Some(callback) = self.api.document_length else {
            return Err(ManjaStatus::INVALID_ARGUMENT);
        };
        let mut length = 0u64;
        // SAFETY: `host_pointer` is valid and `length` is writable.
        let status = unsafe { callback(self.api.host, document, version, &mut length) };
        if status != ManjaStatus::OK {
            return Err(Self::normalize_status(status));
        }
        Ok(length)
    }

    /// Reads document bytes through the host into `buffer`.
    pub(crate) fn document_read(
        &self,
        document: u64,
        version: u64,
        offset: u64,
        buffer: &mut [u8],
    ) -> Result<usize, i32> {
        let Some(callback) = self.api.document_read else {
            return Err(ManjaStatus::INVALID_ARGUMENT);
        };
        let mut written = 0usize;
        // SAFETY: `host_pointer` is valid, `buffer` is writable for its full
        // length, and `written` is writable.
        let status = unsafe {
            callback(
                self.api.host,
                document,
                version,
                offset,
                buffer.as_mut_ptr(),
                buffer.len(),
                &mut written,
            )
        };
        if status != ManjaStatus::OK {
            return Err(Self::normalize_status(status));
        }
        if written > buffer.len() {
            return Err(ManjaStatus::INTERNAL);
        }
        Ok(written)
    }

    pub(crate) fn normalize_status(status: i32) -> i32 {
        if status == ManjaStatus::OK {
            ManjaStatus::OK
        } else if (-9..0).contains(&status) {
            status
        } else {
            ManjaStatus::INTERNAL
        }
    }
}

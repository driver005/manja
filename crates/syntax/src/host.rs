use std::borrow::Cow;
use std::collections::HashMap;
use std::mem::size_of;
use std::ops::Range;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use wrapper::{ManjaHostApiV1, ManjaLanguageDescriptorV1, ManjaStatus, ManjaString, PluginAbi};

use crate::runtime::{LanguageRuntime, RuntimeResolver};
use crate::text::{LineColumn, TextSnapshot};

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
        Ok(Self { api })
    }

    /// Returns true when the host provided a syntax-service registration
    /// callback.
    pub(crate) fn can_register_syntax_service(&self) -> bool {
        self.api.register_syntax_service.is_some()
    }

    /// Registers the syntax service vtable with the host.
    pub(crate) fn register_syntax_service(&self, service: &wrapper::ManjaSyntaxServiceV1) -> i32 {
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

/// Host-backed, read-only document view.
///
/// This type never stores document bytes. Every slice and boundary probe is
/// answered by `document_read`, which keeps the host document authoritative and
/// lets tree-sitter streaming callbacks parse in chunks.
pub(crate) struct HostText {
    host: HostBinding,
    document: u64,
    version: u64,
    len: usize,
    error: AtomicI32,
}

impl HostText {
    /// Creates a view for one document version and queries its byte length.
    pub(crate) fn new(host: HostBinding, document: u64, version: u64) -> Result<Self, i32> {
        let length = host.document_length(document, version)?;
        let len = usize::try_from(length).map_err(|_| ManjaStatus::LIMIT)?;
        Ok(Self {
            host,
            document,
            version,
            len,
            error: AtomicI32::new(ManjaStatus::OK),
        })
    }

    /// Returns the first host read error observed by this view, if any.
    pub(crate) fn error_status(&self) -> i32 {
        self.error.load(Ordering::Relaxed)
    }

    fn record_error(&self, status: i32) {
        let normalized = HostBinding::normalize_status(status);
        if normalized != ManjaStatus::OK {
            self.error.store(normalized, Ordering::Relaxed);
        }
    }

    fn read_raw(&self, range: Range<usize>, out: &mut Vec<u8>) -> Result<(), i32> {
        out.clear();
        if range.start > range.end || range.end > self.len {
            self.record_error(ManjaStatus::INVALID_ARGUMENT);
            return Err(ManjaStatus::INVALID_ARGUMENT);
        }
        let count = range.end - range.start;
        out.resize(count, 0);
        let mut filled = 0usize;
        while filled < count {
            let offset = (range.start + filled) as u64;
            match self
                .host
                .document_read(self.document, self.version, offset, &mut out[filled..])
            {
                Ok(0) => {
                    self.record_error(ManjaStatus::INTERNAL);
                    return Err(ManjaStatus::INTERNAL);
                }
                Ok(written) => filled += written,
                Err(status) => {
                    self.record_error(status);
                    return Err(status);
                }
            }
        }
        Ok(())
    }

    fn read_byte(&self, offset: usize) -> Option<u8> {
        if offset >= self.len {
            return None;
        }
        let mut byte = [0u8; 1];
        match self
            .host
            .document_read(self.document, self.version, offset as u64, &mut byte)
        {
            Ok(1) => Some(byte[0]),
            Ok(_) => {
                self.record_error(ManjaStatus::INTERNAL);
                None
            }
            Err(status) => {
                self.record_error(status);
                None
            }
        }
    }
}

impl TextSnapshot for HostText {
    fn len(&self) -> usize {
        self.len
    }

    fn slice_to_cow(&self, range: Range<usize>) -> Cow<'_, str> {
        let mut bytes = Vec::new();
        if self.read_raw(range, &mut bytes).is_err() {
            return Cow::Owned(String::new());
        }
        match String::from_utf8(bytes) {
            Ok(text) => Cow::Owned(text),
            Err(_) => {
                self.record_error(ManjaStatus::INVALID_ARGUMENT);
                Cow::Owned(String::new())
            }
        }
    }

    fn is_char_boundary(&self, offset: usize) -> bool {
        if offset > self.len {
            return false;
        }
        if offset == 0 || offset == self.len {
            return true;
        }
        match self.read_byte(offset) {
            Some(byte) => (byte & 0xC0) != 0x80,
            None => false,
        }
    }

    fn point_at(&self, byte_offset: usize) -> LineColumn {
        let offset = byte_offset.min(self.len);
        let mut row = 0usize;
        let mut line_start = 0usize;
        let mut position = 0usize;
        let mut buffer = Vec::new();
        while position < offset {
            let end = (position + 4096).min(offset);
            match self.read_raw(position..end, &mut buffer) {
                Ok(()) => {
                    for (relative, byte) in buffer.iter().enumerate() {
                        if *byte == b'\n' {
                            row += 1;
                            line_start = position + relative + 1;
                        }
                    }
                    position = end;
                }
                Err(_) => break,
            }
        }
        LineColumn::new(row, offset - line_start)
    }
}

/// Resolver that asks the host for injected language descriptors and caches
/// compiled runtimes for the lifetime of a session.
pub(crate) struct HostRuntimeResolver {
    host: HostBinding,
    cache: Mutex<HashMap<String, Option<Arc<LanguageRuntime>>>>,
}

impl HostRuntimeResolver {
    /// Creates a resolver bound to one validated host API table.
    pub(crate) fn new(host: HostBinding) -> Self {
        Self {
            host,
            cache: Mutex::new(HashMap::new()),
        }
    }

    fn lock_cache(&self) -> MutexGuard<'_, HashMap<String, Option<Arc<LanguageRuntime>>>> {
        self.cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn load(&self, language_id: &str) -> Option<Arc<LanguageRuntime>> {
        let pointer = self.host.find_language(language_id).ok()?;
        LanguageRuntime::from_descriptor_ptr(pointer)
            .ok()
            .map(Arc::new)
    }
}

impl RuntimeResolver for HostRuntimeResolver {
    fn resolve(&self, language_id: &str) -> Option<Arc<LanguageRuntime>> {
        let key = language_id.trim();
        if key.is_empty() {
            return None;
        }
        {
            let cache = self.lock_cache();
            if let Some(cached) = cache.get(key) {
                return cached.clone();
            }
        }
        let resolved = self.load(key);
        let mut cache = self.lock_cache();
        let entry = cache.entry(key.to_owned()).or_insert(resolved);
        entry.clone()
    }
}

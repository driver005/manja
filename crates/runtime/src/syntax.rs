//! Safe wrapper around a registered C syntax service.

use std::ffi::c_void;
use std::fmt;
use std::mem;
use std::ops::Range;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use wrapper::{
    ManjaByteRange, ManjaEditDeltaV1, ManjaHighlightSinkV1, ManjaHighlightSpanV1, ManjaStatus,
    ManjaString, ManjaSyntaxSession,
};

use crate::abi::AbiReader;
use crate::error::RuntimeError;
use crate::host::ServiceEntry;

/// One document edit in old/new byte coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SyntaxEdit {
    /// Version produced by this edit.
    pub version: u64,
    /// Start byte in the old document.
    pub start_byte: u64,
    /// End byte in the old document.
    pub old_end_byte: u64,
    /// End byte in the new document.
    pub new_end_byte: u64,
}

impl SyntaxEdit {
    /// Creates a safe edit delta.
    #[must_use]
    pub const fn new(version: u64, start_byte: u64, old_end_byte: u64, new_end_byte: u64) -> Self {
        Self {
            version,
            start_byte,
            old_end_byte,
            new_end_byte,
        }
    }
}

/// Owned semantic highlight span.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HighlightSpan {
    pub start_byte: u64,
    pub end_byte: u64,
    pub highlight_id: u32,
    pub flags: u32,
}

/// Owned highlight result with names indexed by `highlight_id`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HighlightBatch {
    pub spans: Vec<HighlightSpan>,
    pub names: Vec<String>,
}

impl HighlightBatch {
    /// Returns the semantic name for a span when its index is valid.
    #[must_use]
    pub fn name_for(&self, span: &HighlightSpan) -> Option<&str> {
        self.names
            .get(span.highlight_id as usize)
            .map(String::as_str)
    }
}

/// Cloneable safe handle to the registered syntax service.
#[derive(Clone)]
pub struct SyntaxService {
    entry: Arc<ServiceEntry>,
}

impl SyntaxService {
    pub(crate) fn new(entry: Arc<ServiceEntry>) -> Self {
        Self { entry }
    }

    /// Plugin identifier that registered the service.
    #[must_use]
    pub fn plugin_id(&self) -> &str {
        &self.entry.plugin_id
    }

    /// Whether the owning plugin is still active.
    #[must_use]
    pub fn is_available(&self) -> bool {
        self.entry.is_active()
    }

    fn ensure_active(&self) -> Result<(), RuntimeError> {
        if self.entry.is_active() {
            Ok(())
        } else {
            Err(RuntimeError::InvalidState {
                message: "syntax service is no longer active".to_owned(),
            })
        }
    }

    /// Creates a plugin-owned syntax session for a document version.
    pub fn create_session(
        &self,
        language_id: &str,
        document: u64,
        version: u64,
    ) -> Result<SyntaxSession, RuntimeError> {
        self.ensure_active()?;
        if language_id.is_empty() {
            return Err(RuntimeError::InvalidArgument {
                message: "language id must not be empty".to_owned(),
            });
        }
        let create = self
            .entry
            .vtable
            .create_session
            .ok_or_else(|| RuntimeError::Internal {
                message: "syntax service is missing create_session".to_owned(),
            })?;
        let mut handle: ManjaSyntaxSession = 0;
        // SAFETY: vtable was validated at registration; instance belongs to the
        // active plugin and host_api remains valid for the service lifetime.
        let status = unsafe {
            create(
                self.entry.vtable.instance,
                &self.entry.host_api,
                ManjaString::from_text(language_id),
                document,
                version,
                &mut handle,
            )
        };
        if status != ManjaStatus::OK {
            return Err(RuntimeError::PluginStatus {
                plugin: self.entry.plugin_id.clone(),
                operation: "create_session".to_owned(),
                status,
            });
        }
        Ok(SyntaxSession {
            service: self.clone(),
            handle,
            document,
        })
    }
}

/// Owned syntax session. Dropping it calls `destroy_session`.
pub struct SyntaxSession {
    service: SyntaxService,
    handle: ManjaSyntaxSession,
    document: u64,
}

impl fmt::Debug for SyntaxSession {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SyntaxSession")
            .field("plugin_id", &self.service.plugin_id())
            .field("document", &self.document)
            .field("handle", &self.handle)
            .finish()
    }
}

impl SyntaxSession {
    /// Document bound to this session.
    #[must_use]
    pub fn document(&self) -> u64 {
        self.document
    }

    /// Applies one incremental edit delta for the bound document.
    pub fn apply_edit(&mut self, edit: SyntaxEdit) -> Result<(), RuntimeError> {
        self.service.ensure_active()?;
        if edit.old_end_byte < edit.start_byte || edit.new_end_byte < edit.start_byte {
            return Err(RuntimeError::InvalidArgument {
                message: "edit delta has end before start".to_owned(),
            });
        }
        let apply = self
            .service
            .entry
            .vtable
            .apply_edit
            .ok_or_else(|| RuntimeError::Internal {
                message: "syntax service is missing apply_edit".to_owned(),
            })?;
        let delta = ManjaEditDeltaV1 {
            version: edit.version,
            start_byte: edit.start_byte,
            old_end_byte: edit.old_end_byte,
            new_end_byte: edit.new_end_byte,
        };
        // SAFETY: session handle belongs to this active service.
        let status = unsafe {
            apply(
                self.service.entry.vtable.instance,
                self.handle,
                self.document,
                &delta,
            )
        };
        if status == ManjaStatus::OK {
            Ok(())
        } else {
            Err(RuntimeError::PluginStatus {
                plugin: self.service.entry.plugin_id.clone(),
                operation: "apply_edit".to_owned(),
                status,
            })
        }
    }

    /// Collects owned highlight spans and semantic names for a document version.
    pub fn highlight(
        &mut self,
        version: u64,
        range: Range<u64>,
    ) -> Result<HighlightBatch, RuntimeError> {
        self.service.ensure_active()?;
        if range.start > range.end {
            return Err(RuntimeError::InvalidArgument {
                message: "highlight range start is after end".to_owned(),
            });
        }
        let highlight =
            self.service
                .entry
                .vtable
                .highlight
                .ok_or_else(|| RuntimeError::Internal {
                    message: "syntax service is missing highlight".to_owned(),
                })?;
        let mut collector = HighlightCollector::new();
        let sink = ManjaHighlightSinkV1 {
            struct_size: mem::size_of::<ManjaHighlightSinkV1>() as u32,
            user_data: (&mut collector as *mut HighlightCollector).cast::<c_void>(),
            emit: Some(HighlightCollector::emit),
        };
        let byte_range = ManjaByteRange::new(range.start, range.end);
        // SAFETY: sink and collector remain valid for the duration of the call;
        // the plugin must not retain the sink.
        let status = unsafe {
            highlight(
                self.service.entry.vtable.instance,
                self.handle,
                self.document,
                version,
                byte_range,
                &sink,
            )
        };
        let sink_status = collector.finish().err();
        if status != ManjaStatus::OK {
            return Err(RuntimeError::PluginStatus {
                plugin: self.service.entry.plugin_id.clone(),
                operation: "highlight".to_owned(),
                status,
            });
        }
        if let Some(sink_status) = sink_status {
            return Err(RuntimeError::PluginStatus {
                plugin: self.service.entry.plugin_id.clone(),
                operation: "highlight_sink".to_owned(),
                status: sink_status,
            });
        }
        Ok(collector.finish_batch())
    }
}

impl Drop for SyntaxSession {
    fn drop(&mut self) {
        if !self.service.is_available() {
            return;
        }
        let Some(destroy) = self.service.entry.vtable.destroy_session else {
            return;
        };
        // SAFETY: session handle belongs to this still-active service instance.
        unsafe { destroy(self.service.entry.vtable.instance, self.handle) };
    }
}

/// Sink-side accumulator used by the safe highlight wrapper.
struct HighlightCollector {
    spans: Vec<HighlightSpan>,
    names: Vec<String>,
    status: i32,
}

impl HighlightCollector {
    fn new() -> Self {
        Self {
            spans: Vec::new(),
            names: Vec::new(),
            status: ManjaStatus::OK,
        }
    }

    fn finish(&self) -> Result<(), i32> {
        if self.status == ManjaStatus::OK {
            Ok(())
        } else {
            Err(self.status)
        }
    }

    fn finish_batch(self) -> HighlightBatch {
        HighlightBatch {
            spans: self.spans,
            names: self.names,
        }
    }

    fn try_collect(
        &mut self,
        spans_pointer: *const ManjaHighlightSpanV1,
        span_count: usize,
        names_pointer: *const ManjaString,
        name_count: usize,
    ) -> Result<(), i32> {
        if span_count > 0 && spans_pointer.is_null() {
            return Err(ManjaStatus::INVALID_ARGUMENT);
        }
        if name_count > 0 && names_pointer.is_null() {
            return Err(ManjaStatus::INVALID_ARGUMENT);
        }
        if span_count > 1_000_000 || name_count > 1_000_000 {
            return Err(ManjaStatus::LIMIT);
        }
        // SAFETY: plugin supplies arrays of the given counts for this callback.
        let raw_spans: &[ManjaHighlightSpanV1] = if span_count == 0 {
            &[]
        } else {
            unsafe { std::slice::from_raw_parts(spans_pointer, span_count) }
        };
        // SAFETY: plugin supplies arrays of the given counts for this callback.
        let raw_names: &[ManjaString] = if name_count == 0 {
            &[]
        } else {
            unsafe { std::slice::from_raw_parts(names_pointer, name_count) }
        };
        let mut local_names = Vec::with_capacity(name_count);
        for raw_name in raw_names {
            // SAFETY: name string is borrowed for this callback.
            let text = unsafe { AbiReader::string(*raw_name, "highlight.name") }?;
            local_names.push(text);
        }
        let offset = u32::try_from(self.names.len()).map_err(|_| ManjaStatus::LIMIT)?;
        let mut local_spans = Vec::with_capacity(span_count);
        for raw in raw_spans {
            if raw.start_byte > raw.end_byte {
                return Err(ManjaStatus::INVALID_ARGUMENT);
            }
            if raw.highlight_id as usize >= local_names.len() {
                return Err(ManjaStatus::INVALID_ARGUMENT);
            }
            let highlight_id = offset
                .checked_add(raw.highlight_id)
                .ok_or(ManjaStatus::LIMIT)?;
            local_spans.push(HighlightSpan {
                start_byte: raw.start_byte,
                end_byte: raw.end_byte,
                highlight_id,
                flags: raw.flags,
            });
        }
        self.names.extend(local_names);
        self.spans.extend(local_spans);
        Ok(())
    }

    fn collect(
        &mut self,
        spans_pointer: *const ManjaHighlightSpanV1,
        span_count: usize,
        names_pointer: *const ManjaString,
        name_count: usize,
    ) -> i32 {
        match self.try_collect(spans_pointer, span_count, names_pointer, name_count) {
            Ok(()) => ManjaStatus::OK,
            Err(status) => {
                self.status = status;
                status
            }
        }
    }

    // SAFETY: called by the plugin through ManjaHighlightSinkV1.emit with a
    // pointer to this stack collector and borrowed arrays valid for the call.
    unsafe extern "C" fn emit(
        user_data: *mut c_void,
        spans: *const ManjaHighlightSpanV1,
        span_count: usize,
        names: *const ManjaString,
        name_count: usize,
    ) -> i32 {
        if user_data.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        // SAFETY: user_data points to the collector owned by highlight().
        let collector = unsafe { &mut *user_data.cast::<HighlightCollector>() };
        let status = catch_unwind(AssertUnwindSafe(|| {
            collector.collect(spans, span_count, names, name_count)
        }))
        .unwrap_or(ManjaStatus::INTERNAL);
        if status != ManjaStatus::OK {
            collector.status = status;
        }
        status
    }
}

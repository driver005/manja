use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};

use abi::{AbiConvert, ManjaHighlightSinkV1, ManjaHighlightSpanV1, ManjaStatus, ManjaString};

use crate::syntax::HighlightBatch;
use crate::types::HighlightSpan;

/// Sink-side accumulator used by the app syntax wrapper.
pub(crate) struct HighlightCollector {
    pub(crate) spans: Vec<HighlightSpan>,
    pub(crate) names: Vec<String>,
    pub(crate) status: i32,
}

impl HighlightCollector {
    /// Creates an empty collector with OK status.
    pub(crate) fn new() -> Self {
        Self {
            spans: Vec::new(),
            names: Vec::new(),
            status: ManjaStatus::OK,
        }
    }

    /// Releases accumulated highlight data.
    #[allow(dead_code)]
    pub(crate) fn destroy(mut self) {
        self.spans.clear();
        self.names.clear();
        self.status = ManjaStatus::OK;
    }

    /// Returns the first sink error recorded during collection.
    pub(crate) fn finish(&self) -> Result<(), i32> {
        if self.status == ManjaStatus::OK {
            Ok(())
        } else {
            Err(self.status)
        }
    }

    /// Consumes the collector into an owned highlight batch.
    pub(crate) fn finish_batch(self) -> HighlightBatch {
        HighlightBatch {
            spans: self.spans,
            names: self.names,
        }
    }

    /// Validates and copies one emitted span/name batch.
    pub(crate) fn try_collect(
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
            let text =
                unsafe { AbiConvert::string("name", *raw_name) }.map_err(|error| error.status())?;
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
            local_spans.push(HighlightSpan::new(
                raw.start_byte,
                raw.end_byte,
                highlight_id,
                raw.flags,
            ));
        }
        self.names.extend(local_names);
        self.spans.extend(local_spans);
        Ok(())
    }

    /// Collects one batch and records any error status.
    pub(crate) fn collect(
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

    /// Builds the C highlight sink table whose `emit` updates this collector.
    pub(crate) fn vtable(&mut self) -> ManjaHighlightSinkV1 {
        ManjaHighlightSinkV1 {
            struct_size: std::mem::size_of::<ManjaHighlightSinkV1>() as u32,
            user_data: (self as *mut Self).cast::<c_void>(),
            emit: Some(Self::emit),
        }
    }

    // SAFETY: called by the plugin through ManjaHighlightSinkV1.emit with a
    // pointer to this stack collector and borrowed arrays valid for the call.
    pub(crate) unsafe extern "C" fn emit(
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

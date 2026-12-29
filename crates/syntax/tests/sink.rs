#![allow(dead_code)]

use std::ffi::c_void;
use std::mem::size_of;

use abi::{ManjaHighlightSinkV1, ManjaHighlightSpanV1, ManjaStatus, ManjaString};

#[derive(Default)]
pub(super) struct SinkState {
    pub(super) spans: Vec<ManjaHighlightSpanV1>,
    pub(super) names: Vec<String>,
    pub(super) emit_calls: usize,
    pub(super) emit_status: Option<i32>,
}

impl SinkState {
    pub(super) fn with_status(status: i32) -> Self {
        Self {
            emit_status: Some(status),
            ..Self::default()
        }
    }

    pub(super) fn vtable(&mut self) -> ManjaHighlightSinkV1 {
        ManjaHighlightSinkV1 {
            struct_size: size_of::<ManjaHighlightSinkV1>() as u32,
            user_data: (self as *mut SinkState).cast::<c_void>(),
            emit: Some(Self::emit_cb),
        }
    }

    pub(super) unsafe extern "C" fn emit_cb(
        user_data: *mut c_void,
        spans: *const ManjaHighlightSpanV1,
        span_count: usize,
        names: *const ManjaString,
        name_count: usize,
    ) -> i32 {
        if user_data.is_null()
            || (span_count > 0 && spans.is_null())
            || (name_count > 0 && names.is_null())
        {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        // SAFETY: user_data points to the live SinkState in the test.
        let state = unsafe { &mut *(user_data as *mut SinkState) };
        state.emit_calls += 1;
        // SAFETY: pointers are non-null when counts are non-zero and valid for
        // the duration of the emit call.
        let span_slice = if span_count == 0 {
            &[][..]
        } else {
            unsafe { std::slice::from_raw_parts(spans, span_count) }
        };
        // SAFETY: see above.
        let name_slice = if name_count == 0 {
            &[][..]
        } else {
            unsafe { std::slice::from_raw_parts(names, name_count) }
        };
        state.spans = span_slice.to_vec();
        state.names = name_slice
            .iter()
            .map(|name| name.to_str().unwrap_or("<invalid>").to_owned())
            .collect();
        state.emit_status.unwrap_or(ManjaStatus::OK)
    }

    pub(super) fn has_span_named(&self, name: &str) -> bool {
        self.spans.iter().any(|span| {
            self.names
                .get(span.highlight_id as usize)
                .is_some_and(|capture| capture == name || capture.starts_with(&format!("{name}.")))
        })
    }

    pub(super) fn has_name_containing(&self, fragment: &str) -> bool {
        self.names.iter().any(|name| name.contains(fragment))
    }
}

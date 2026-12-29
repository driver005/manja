use std::ptr;

use abi::{MAX_STRING_BYTES, ManjaHighlightSpanV1, ManjaString};

use super::*;
use crate::types::HighlightSpan;

fn raw_span(start: u64, end: u64, highlight_id: u32, flags: u32) -> ManjaHighlightSpanV1 {
    ManjaHighlightSpanV1 {
        start_byte: start,
        end_byte: end,
        highlight_id,
        flags,
    }
}

#[test]
fn batch_new_names_and_destroy() {
    let batch = HighlightBatch::new();
    assert!(batch.spans.is_empty());
    assert!(batch.names.is_empty());

    let batch = HighlightBatch {
        spans: vec![HighlightSpan::new(0, 4, 1, 0)],
        names: vec!["keyword".to_owned(), "function".to_owned()],
    };
    assert_eq!(batch.name_for(&batch.spans[0]), Some("function"));
    assert_eq!(batch.name_for(&HighlightSpan::new(0, 1, 9, 0)), None);
    batch.destroy();
}

#[test]
fn collector_new_finish_and_batch_conversion() {
    let mut collector = HighlightCollector::new();
    assert!(collector.spans.is_empty());
    assert!(collector.names.is_empty());
    collector.finish().expect("initial finish is ok");
    let collect_result = collector.try_collect(ptr::null(), 0, ptr::null(), 0);
    assert_eq!(collect_result, Ok(()));
    assert_eq!(
        collector.collect(ptr::null(), 0, ptr::null(), 0),
        abi::ManjaStatus::OK
    );
    let batch = collector.finish_batch();
    assert!(batch.spans.is_empty());
    assert!(batch.names.is_empty());

    let mut failing = HighlightCollector::new();
    failing.status = abi::ManjaStatus::PLUGIN;
    assert_eq!(failing.finish(), Err(abi::ManjaStatus::PLUGIN));
    failing.destroy();
}

#[test]
fn collector_try_collect_validates_arrays_and_spans() {
    let mut collector = HighlightCollector::new();
    let span = raw_span(0, 1, 0, 0);
    assert_eq!(
        collector.try_collect(ptr::null(), 1, ptr::null(), 0),
        Err(abi::ManjaStatus::INVALID_ARGUMENT)
    );
    assert_eq!(
        collector.try_collect(ptr::null(), 0, ptr::null(), 1),
        Err(abi::ManjaStatus::INVALID_ARGUMENT)
    );
    assert_eq!(
        collector.try_collect(&span, 1_000_001, ptr::null(), 0),
        Err(abi::ManjaStatus::LIMIT)
    );
    let name = ManjaString::from_text("name");
    assert_eq!(
        collector.try_collect(ptr::null(), 0, &name, 1_000_001),
        Err(abi::ManjaStatus::LIMIT)
    );

    let names = [
        ManjaString::from_text("keyword"),
        ManjaString::from_text("string"),
    ];
    let spans = [raw_span(1, 3, 1, 7), raw_span(4, 8, 0, 0)];
    collector
        .try_collect(spans.as_ptr(), spans.len(), names.as_ptr(), names.len())
        .expect("valid batch");
    assert_eq!(collector.names, vec!["keyword", "string"]);
    assert_eq!(collector.spans.len(), 2);
    assert_eq!(collector.spans[0].start_byte, 1);
    assert_eq!(collector.spans[0].end_byte, 3);
    assert_eq!(collector.spans[0].highlight_id, 1);
    assert_eq!(collector.spans[0].flags, 7);
    assert_eq!(collector.spans[1].highlight_id, 0);

    let extra_names = [ManjaString::from_text("function")];
    let extra_spans = [raw_span(10, 12, 0, 3)];
    collector
        .try_collect(
            extra_spans.as_ptr(),
            extra_spans.len(),
            extra_names.as_ptr(),
            extra_names.len(),
        )
        .expect("second batch");
    assert_eq!(collector.names, vec!["keyword", "string", "function"]);
    assert_eq!(collector.spans.len(), 3);
    assert_eq!(collector.spans[2].highlight_id, 2);
    assert_eq!(collector.spans[2].flags, 3);
    let batch = collector.finish_batch();
    assert_eq!(batch.names.len(), 3);
    assert_eq!(batch.spans[2].highlight_id, 2);
}

#[test]
fn collector_try_collect_rejects_invalid_names_and_spans() {
    let invalid_bytes = [0xff_u8];
    let bad_names = [ManjaString::from_bytes(&invalid_bytes)];
    let mut collector = HighlightCollector::new();
    assert_eq!(
        collector.try_collect(ptr::null(), 0, bad_names.as_ptr(), 1),
        Err(abi::ManjaStatus::INVALID_ARGUMENT)
    );

    let null_names = [ManjaString {
        data: ptr::null(),
        len: 2,
    }];
    assert_eq!(
        collector.try_collect(ptr::null(), 0, null_names.as_ptr(), 1),
        Err(abi::ManjaStatus::INVALID_ARGUMENT)
    );

    let oversized_names = [ManjaString {
        data: b"x".as_ptr().cast(),
        len: MAX_STRING_BYTES + 1,
    }];
    assert_eq!(
        collector.try_collect(ptr::null(), 0, oversized_names.as_ptr(), 1),
        Err(abi::ManjaStatus::LIMIT)
    );

    let names = [ManjaString::from_text("keyword")];
    let reversed = [raw_span(5, 2, 0, 0)];
    assert_eq!(
        collector.try_collect(reversed.as_ptr(), 1, names.as_ptr(), 1),
        Err(abi::ManjaStatus::INVALID_ARGUMENT)
    );
    let bad_id = [raw_span(0, 2, 1, 0)];
    assert_eq!(
        collector.try_collect(bad_id.as_ptr(), 1, names.as_ptr(), 1),
        Err(abi::ManjaStatus::INVALID_ARGUMENT)
    );
    let no_names = [raw_span(0, 2, 0, 0)];
    assert_eq!(
        collector.try_collect(no_names.as_ptr(), 1, ptr::null(), 0),
        Err(abi::ManjaStatus::INVALID_ARGUMENT)
    );
    assert!(collector.spans.is_empty());
    assert!(collector.names.is_empty());
    collector.destroy();
}

#[test]
fn collector_collect_records_status_and_emit_dispatch() {
    let mut collector = HighlightCollector::new();
    assert_eq!(
        collector.collect(ptr::null(), 1, ptr::null(), 0),
        abi::ManjaStatus::INVALID_ARGUMENT
    );
    assert_eq!(collector.status, abi::ManjaStatus::INVALID_ARGUMENT);
    assert_eq!(collector.finish(), Err(abi::ManjaStatus::INVALID_ARGUMENT));

    // SAFETY: null user_data is explicitly validated.
    assert_eq!(
        unsafe { HighlightCollector::emit(ptr::null_mut(), ptr::null(), 0, ptr::null(), 0) },
        abi::ManjaStatus::INVALID_ARGUMENT
    );

    let mut emitted = HighlightCollector::new();
    let user_data = ptr::from_mut(&mut emitted).cast::<std::ffi::c_void>();
    let names = [ManjaString::from_text("keyword")];
    let spans = [raw_span(0, 1, 0, 0)];
    // SAFETY: user_data points to emitted and arrays live for the call.
    let status =
        unsafe { HighlightCollector::emit(user_data, spans.as_ptr(), 1, names.as_ptr(), 1) };
    assert_eq!(status, abi::ManjaStatus::OK);
    assert_eq!(emitted.status, abi::ManjaStatus::OK);
    assert_eq!(emitted.spans.len(), 1);
    assert_eq!(emitted.names, vec!["keyword"]);

    // SAFETY: user_data points to emitted; invalid span array sets status.
    let status = unsafe { HighlightCollector::emit(user_data, ptr::null(), 1, ptr::null(), 0) };
    assert_eq!(status, abi::ManjaStatus::INVALID_ARGUMENT);
    assert_eq!(emitted.status, abi::ManjaStatus::INVALID_ARGUMENT);
    assert_eq!(emitted.finish(), Err(abi::ManjaStatus::INVALID_ARGUMENT));
}

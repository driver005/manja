#![allow(dead_code)]

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use abi::{
    ManjaByteRange, ManjaEditDeltaV1, ManjaHighlightSinkV1, ManjaHostApiV1, ManjaStatus,
    ManjaString, ManjaSyntaxSession, SyntaxServiceHandler,
};

pub(super) struct GlueTestHandler {
    pub(super) create_calls: AtomicUsize,
    pub(super) apply_calls: AtomicUsize,
    pub(super) highlight_calls: AtomicUsize,
    pub(super) destroy_calls: AtomicUsize,
    pub(super) panic_create: AtomicBool,
    pub(super) panic_apply: AtomicBool,
    pub(super) panic_highlight: AtomicBool,
    pub(super) panic_destroy: AtomicBool,
}

impl GlueTestHandler {
    pub(super) fn new() -> Self {
        Self {
            create_calls: AtomicUsize::new(0),
            apply_calls: AtomicUsize::new(0),
            highlight_calls: AtomicUsize::new(0),
            destroy_calls: AtomicUsize::new(0),
            panic_create: AtomicBool::new(false),
            panic_apply: AtomicBool::new(false),
            panic_highlight: AtomicBool::new(false),
            panic_destroy: AtomicBool::new(false),
        }
    }

    pub(super) fn handler_pointer(&mut self) -> *mut Self {
        self as *mut Self
    }
}

impl SyntaxServiceHandler for GlueTestHandler {
    fn create_session(
        &self,
        _host: *const ManjaHostApiV1,
        _language_id: ManjaString,
        _document: u64,
        _version: u64,
        out_session: *mut ManjaSyntaxSession,
    ) -> i32 {
        self.create_calls.fetch_add(1, Ordering::SeqCst);
        if self.panic_create.load(Ordering::SeqCst) {
            panic!("test create_session panic");
        }
        if out_session.is_null() {
            return ManjaStatus::INVALID_ARGUMENT;
        }
        // SAFETY: out_session is non-null and writable for this callback.
        unsafe { out_session.write(7) };
        ManjaStatus::OK
    }

    fn apply_edit(
        &self,
        _session: ManjaSyntaxSession,
        _document: u64,
        _delta: *const ManjaEditDeltaV1,
    ) -> i32 {
        self.apply_calls.fetch_add(1, Ordering::SeqCst);
        if self.panic_apply.load(Ordering::SeqCst) {
            panic!("test apply_edit panic");
        }
        ManjaStatus::OK
    }

    fn highlight(
        &self,
        _session: ManjaSyntaxSession,
        _document: u64,
        _version: u64,
        _range: ManjaByteRange,
        _sink: *const ManjaHighlightSinkV1,
    ) -> i32 {
        self.highlight_calls.fetch_add(1, Ordering::SeqCst);
        if self.panic_highlight.load(Ordering::SeqCst) {
            panic!("test highlight panic");
        }
        ManjaStatus::OK
    }

    fn destroy_session(&self, _session: ManjaSyntaxSession) {
        self.destroy_calls.fetch_add(1, Ordering::SeqCst);
        if self.panic_destroy.load(Ordering::SeqCst) {
            panic!("test destroy_session panic");
        }
    }
}

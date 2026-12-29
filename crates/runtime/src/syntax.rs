//! Safe wrapper around a registered C syntax service.

use std::ffi::c_void;
use std::fmt;
use std::mem;
use std::ops::Range;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use abi::{
    ManjaByteRange, ManjaEditDeltaV1, ManjaHighlightSinkV1, ManjaHighlightSpanV1, ManjaStatus,
    ManjaString, ManjaSyntaxSession,
};

use crate::error::RuntimeError;
use crate::host::ServiceEntry;
use crate::loader::PluginLoader;

pub use crate::types::HighlightSpan;
pub use batch::HighlightBatch;
mod batch;
pub use service::SyntaxService;
mod service;
pub use session::SyntaxSession;
mod session;
use collector::HighlightCollector;
mod collector;

#[cfg(test)]
#[path = "../tests/collector.rs"]
mod tests;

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

    /// Releases the edit; it is a plain value.
    pub fn destroy(self) {
        let _ = self;
    }
}

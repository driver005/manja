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

pub use crate::types::{HighlightSpan, SyntaxEdit};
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

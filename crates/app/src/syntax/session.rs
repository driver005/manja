use std::fmt;
use std::ops::Range;

use abi::{ManjaByteRange, ManjaEditDeltaV1, ManjaLanguageCatalogV1, SyntaxCall, SyntaxReply};
use runtime::{PluginService, RuntimeError};

use crate::syntax::{HighlightBatch, HighlightCollector};
use crate::types::SyntaxEdit;

/// Owned syntax session handle backed by the generic runtime service.
pub(crate) struct SyntaxSession {
    service: PluginService<abi::SyntaxService>,
    handle: abi::ManjaSession,
    document: u64,
    destroyed: bool,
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
    fn new(
        service: PluginService<abi::SyntaxService>,
        handle: abi::ManjaSession,
        document: u64,
    ) -> Self {
        Self {
            service,
            handle,
            document,
            destroyed: false,
        }
    }

    /// Creates a plugin-owned syntax session for a document version.
    pub(crate) fn create(
        service: &PluginService<abi::SyntaxService>,
        catalog: ManjaLanguageCatalogV1,
        document: u64,
        version: u64,
    ) -> Result<Self, RuntimeError> {
        if !service.is_available() {
            return Err(RuntimeError::InvalidState {
                message: "syntax service is no longer active".to_owned(),
            });
        }
        if catalog.primary.is_null() || catalog.language_count == 0 || catalog.languages.is_null() {
            return Err(RuntimeError::InvalidArgument {
                message: "language catalog must contain a primary descriptor".to_owned(),
            });
        }
        let reply = service.compute(SyntaxCall::CreateSession {
            catalog,
            document,
            version,
        })?;
        match reply {
            SyntaxReply::Session(handle) => Ok(Self::new(service.clone(), handle, document)),
            SyntaxReply::Done => Err(Self::unexpected_reply("create_session")),
        }
    }

    /// Consumes the session and releases its plugin handle.
    #[allow(dead_code)]
    pub(crate) fn destroy(mut self) {
        self.release();
    }

    /// Releases the plugin session handle exactly once.
    fn release(&mut self) {
        if self.destroyed {
            return;
        }
        self.destroyed = true;
        if !self.service.is_available() {
            return;
        }
        let _ = self.service.compute(SyntaxCall::DestroySession {
            session: self.handle,
        });
    }

    /// Document bound to this session.
    #[must_use]
    #[allow(dead_code)]
    pub(crate) fn document(&self) -> u64 {
        self.document
    }

    /// Applies one incremental edit delta for the bound document.
    pub(crate) fn apply_edit(&mut self, edit: SyntaxEdit) -> Result<(), RuntimeError> {
        if edit.old_end_byte < edit.start_byte || edit.new_end_byte < edit.start_byte {
            return Err(RuntimeError::InvalidArgument {
                message: "edit delta has end before start".to_owned(),
            });
        }
        let delta = ManjaEditDeltaV1 {
            version: edit.version,
            start_byte: edit.start_byte,
            old_end_byte: edit.old_end_byte,
            new_end_byte: edit.new_end_byte,
        };
        let reply = self.service.compute(SyntaxCall::ApplyEdit {
            session: self.handle,
            document: self.document,
            delta,
        })?;
        match reply {
            SyntaxReply::Done => Ok(()),
            SyntaxReply::Session(_) => Err(Self::unexpected_reply("apply_edit")),
        }
    }

    /// Collects owned highlight spans and semantic names for a document version.
    pub(crate) fn highlight(
        &mut self,
        version: u64,
        range: Range<u64>,
    ) -> Result<HighlightBatch, RuntimeError> {
        if range.start > range.end {
            return Err(RuntimeError::InvalidArgument {
                message: "highlight range start is after end".to_owned(),
            });
        }
        let mut collector = HighlightCollector::new();
        let sink = collector.vtable();
        let reply = self.service.compute(SyntaxCall::Highlight {
            session: self.handle,
            document: self.document,
            version,
            range: ManjaByteRange::new(range.start, range.end),
            sink,
        })?;
        if !matches!(reply, SyntaxReply::Done) {
            return Err(Self::unexpected_reply("highlight"));
        }
        if let Err(status) = collector.finish() {
            return Err(RuntimeError::PluginStatus {
                plugin: self.service.plugin_id().to_owned(),
                operation: "highlight_sink".to_owned(),
                status,
            });
        }
        Ok(collector.finish_batch())
    }

    fn unexpected_reply(operation: &str) -> RuntimeError {
        RuntimeError::Internal {
            message: format!("syntax service returned the wrong reply for {operation}"),
        }
    }
}

impl Drop for SyntaxSession {
    fn drop(&mut self) {
        self.release();
    }
}

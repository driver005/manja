use super::*;

/// Owned syntax session. Dropping it calls `destroy_session`.
pub struct SyntaxSession {
    pub(super) service: SyntaxService,
    pub(super) handle: ManjaSyntaxSession,
    pub(super) document: u64,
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
    pub(crate) fn new(service: SyntaxService, handle: ManjaSyntaxSession, document: u64) -> Self {
        Self {
            service,
            handle,
            document,
            destroyed: false,
        }
    }

    /// Consumes the session and releases its plugin handle.
    pub fn destroy(mut self) {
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
        let Some(destroy) = self.service.entry.vtable.destroy_session else {
            return;
        };
        // SAFETY: session handle belongs to this still-active service instance.
        unsafe { destroy(self.service.entry.vtable.instance, self.handle) };
    }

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
        self.release();
    }
}

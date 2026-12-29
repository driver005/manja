use super::*;

/// Cloneable safe handle to the registered syntax service.
#[derive(Clone)]
pub struct SyntaxService {
    pub(super) entry: Arc<ServiceEntry>,
}

impl SyntaxService {
    pub(crate) fn new(entry: Arc<ServiceEntry>) -> Self {
        Self { entry }
    }

    /// Consumes the handle and releases its service reference.
    pub fn destroy(self) {
        let Self { entry } = self;
        drop(entry);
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

    pub(super) fn ensure_active(&self) -> Result<(), RuntimeError> {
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
        Ok(SyntaxSession::new(self.clone(), handle, document))
    }
}

use abi::{ManjaDocumentServiceV1, ManjaHostApiV1, ManjaStatus};

/// Safe view of the host callback table passed to a [`super::HostPlugin`] during
/// activation.
///
/// The runtime constructs this value for one activation call. It exposes only
/// safe host operations and never hands out the raw ABI table or context.
pub struct HostApi<'a> {
    api: &'a ManjaHostApiV1,
}

impl<'a> HostApi<'a> {
    pub(crate) fn new(api: &'a ManjaHostApiV1) -> Self {
        Self { api }
    }

    /// Consumes the borrowed host view; it owns no resources.
    pub(crate) fn destroy(self) {
        let _ = self;
    }

    /// Registers a document service vtable with the host.
    ///
    /// The host validates and copies the vtable, returning the resulting ABI
    /// status code.
    pub fn register_document_service(&self, service: &ManjaDocumentServiceV1) -> i32 {
        let Some(register) = self.api.register_document_service else {
            return ManjaStatus::INVALID_STATE;
        };
        // SAFETY: the runtime built the host table with a live context and
        // keeps it alive for the duration of the activation call.
        unsafe { register(self.api.host, service) }
    }
}

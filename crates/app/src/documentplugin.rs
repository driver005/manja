//! App-owned host plugin exposing editor snapshots as a runtime document
//! service.

use std::sync::Arc;

use runtime::{
    DocumentServiceGlue, HostApi, HostPlugin, ManjaDocumentServiceV1, ManjaStatus, PluginKind,
    PluginManifest,
};

use crate::consts::DOCUMENT_PLUGIN_ID;
use crate::document::AppDocumentProvider;

/// In-process document plugin that registers the app snapshot store with the
/// plugin runtime through the ordinary host-plugin lifecycle.
pub struct DocumentPlugin {
    provider: Arc<AppDocumentProvider>,
}

impl DocumentPlugin {
    /// Creates a document plugin backed by `provider`.
    #[must_use]
    pub fn new(provider: Arc<AppDocumentProvider>) -> Self {
        Self { provider }
    }

    /// Releases the plugin's reference to the snapshot provider.
    #[allow(dead_code)]
    pub fn destroy(self) {
        let Self { provider } = self;
        drop(provider);
    }

    /// Builds the manifest used to register this plugin with a runtime.
    #[must_use]
    pub fn manifest() -> PluginManifest {
        PluginManifest::new(
            DOCUMENT_PLUGIN_ID,
            env!("CARGO_PKG_VERSION"),
            "1.0",
            PluginKind::Document,
        )
    }
}

impl HostPlugin for DocumentPlugin {
    fn activate(&self, host: &HostApi<'_>) -> i32 {
        // SAFETY: the runtime plugin record keeps this Arc alive for the
        // lifetime of the registered service, so the handler pointer is stable.
        let service: ManjaDocumentServiceV1 = unsafe {
            DocumentServiceGlue::<AppDocumentProvider>::with_handler(
                Arc::as_ptr(&self.provider).cast_mut(),
            )
        };
        host.register_document_service(&service)
    }

    fn deactivate(&self) -> i32 {
        ManjaStatus::OK
    }
}

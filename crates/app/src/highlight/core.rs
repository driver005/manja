use std::collections::HashMap;
use std::ops::Range;
use std::path::Path;
use std::sync::Arc;

use editor::{Editor, Version};
use runtime::{PluginRuntime, PluginService, RuntimeError};

use crate::consts::DOCUMENT_PLUGIN_ID;
use crate::document::AppDocumentProvider;
use crate::documentplugin::DocumentPlugin;
use crate::highlight::span::TokenSpan;
use crate::highlight::{HighlightProvider, TokenClass};
use crate::language::LanguageResolver;
use crate::syntax::{HighlightBatch, SyntaxSession};
use crate::types::{LanguageResolution, SyntaxEdit};

/// Plugin-runtime-backed highlight provider for the visible editor range.
pub struct SyntaxHighlighter {
    pub(super) runtime: PluginRuntime,
    pub(super) provider: Arc<AppDocumentProvider>,
    pub(super) service: Option<PluginService<abi::SyntaxService>>,
    pub(super) document: Option<u64>,
    pub(super) language: Option<String>,
    pub(super) session: Option<SyntaxSession>,
    pub(super) session_version: Option<u64>,
    pub(super) batch: Option<HighlightBatch>,
    pub(super) range: Option<Range<usize>>,
    pub(super) classes: HashMap<u32, TokenClass>,
    pub(super) last_error: Option<String>,
}

impl SyntaxHighlighter {
    /// Creates a highlighter from plugins discovered in `plugin_dir`, connected
    /// to an app document provider.
    ///
    /// Plugin loading, activation, or missing-service failures degrade to plain
    /// text rendering and are recorded in [`Self::error`]; they never panic.
    #[must_use]
    pub fn new(plugin_dir: impl AsRef<Path>) -> Self {
        let provider = Arc::new(AppDocumentProvider::new());
        let mut runtime = PluginRuntime::new();
        let mut last_error = None;
        let registration = runtime.register_host_plugin(
            DocumentPlugin::manifest(),
            Arc::new(DocumentPlugin::new(Arc::clone(&provider))),
        );
        let service = match registration {
            Ok(()) => match Self::load_plugins(&mut runtime, plugin_dir.as_ref()) {
                Ok(()) => match runtime.service::<abi::SyntaxService>() {
                    Some(service) => Some(service),
                    None => {
                        last_error = Some(String::from("syntax service is not registered"));
                        None
                    }
                },
                Err(error) => {
                    last_error = Some(error.to_string());
                    let _ = runtime.shutdown();
                    None
                }
            },
            Err(error) => {
                last_error = Some(error.to_string());
                None
            }
        };
        Self::from_runtime(runtime, provider, service, last_error)
    }

    /// Loads and activates every plugin directory entry from `plugin_dir`.
    pub(super) fn load_plugins(
        runtime: &mut PluginRuntime,
        plugin_dir: &Path,
    ) -> Result<(), RuntimeError> {
        runtime.load_plugins_dir(plugin_dir)?;
        runtime.activate(DOCUMENT_PLUGIN_ID)?;
        runtime.activate_all()
    }

    pub(super) fn from_runtime(
        runtime: PluginRuntime,
        provider: Arc<AppDocumentProvider>,
        service: Option<PluginService<abi::SyntaxService>>,
        last_error: Option<String>,
    ) -> Self {
        Self {
            runtime,
            provider,
            service,
            document: None,
            language: None,
            session: None,
            session_version: None,
            batch: None,
            range: None,
            classes: HashMap::new(),
            last_error,
        }
    }

    /// Explicitly releases the session, highlight cache, document snapshots,
    /// and plugin runtime. Shutdown is idempotent so the `Drop` fallback is a
    /// no-op afterward.
    #[allow(dead_code)]
    pub fn destroy(mut self) {
        HighlightProvider::reset(&mut self);
        self.session = None;
        self.session_version = None;
        self.language = None;
        self.service = None;
        self.batch = None;
        self.range = None;
        self.classes.clear();
        self.last_error = None;
        let _ = self.runtime.shutdown();
    }

    /// Whether a live syntax service was obtained from the runtime.
    #[must_use]
    pub fn has_syntax_service(&self) -> bool {
        self.service.is_some()
    }

    /// Returns the last deterministic plugin/service error, when present.
    #[must_use]
    pub fn error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    /// Returns the app-owned snapshot provider registered with the runtime.
    #[must_use]
    pub fn document_provider(&self) -> &Arc<AppDocumentProvider> {
        &self.provider
    }

    /// Publishes the editor's current immutable rope snapshot.
    pub fn publish_current_snapshot(&self, editor: &Editor) {
        self.provider.publish_editor(editor);
    }

    pub(super) fn clear_highlight(&mut self) {
        self.batch = None;
        self.range = None;
        self.classes.clear();
    }

    pub(super) fn clear_document_state(&mut self) {
        self.session = None;
        self.session_version = None;
        self.language = None;
        self.clear_highlight();
    }

    pub(super) fn open_session(
        &mut self,
        service: &PluginService<abi::SyntaxService>,
        resolution: &LanguageResolution,
        document: u64,
        version: u64,
    ) -> bool {
        let catalog = LanguageResolver::catalog(resolution);
        match SyntaxSession::create(service, catalog, document, version) {
            Ok(session) => {
                self.session = Some(session);
                self.session_version = Some(version);
                self.clear_highlight();
                self.last_error = None;
                true
            }
            Err(error) => {
                self.last_error = Some(error.to_string());
                self.session = None;
                self.session_version = None;
                self.clear_highlight();
                false
            }
        }
    }

    pub(super) fn try_apply_incremental(
        &mut self,
        editor: &Editor,
        document: u64,
        version: u64,
    ) -> bool {
        let Some(session_version) = self.session_version else {
            return false;
        };
        if !self.provider.contains(document, session_version) {
            return false;
        }
        let Ok(deltas) = editor.edits_since(session_version) else {
            return false;
        };
        if deltas.len() != 1 {
            return false;
        }
        let delta = &deltas[0];
        if delta.version != version {
            return false;
        }
        let (Ok(start_byte), Ok(old_end_byte), Ok(new_end_byte)) = (
            u64::try_from(delta.start_byte),
            u64::try_from(delta.old_end_byte),
            u64::try_from(delta.new_end_byte),
        ) else {
            return false;
        };
        let edit = SyntaxEdit::new(delta.version, start_byte, old_end_byte, new_end_byte);
        let Some(session) = self.session.as_mut() else {
            return false;
        };
        match session.apply_edit(edit) {
            Ok(()) => {
                self.session_version = Some(version);
                self.clear_highlight();
                true
            }
            Err(error) => {
                self.last_error = Some(error.to_string());
                false
            }
        }
    }

    pub(super) fn class_map(batch: &HighlightBatch) -> HashMap<u32, TokenClass> {
        batch
            .names
            .iter()
            .enumerate()
            .map(|(index, name)| (index as u32, TokenClass::from_highlight_name(name)))
            .collect()
    }
}

impl HighlightProvider for SyntaxHighlighter {
    fn reset(&mut self) {
        if let Some(document) = self.document.take() {
            self.document_provider().remove_document(document);
        }
        self.clear_document_state();
    }

    fn prepare(&mut self, editor: &Editor, visible_range: Range<usize>) {
        let document = editor.id().get();
        let version = editor.version();
        self.publish_current_snapshot(editor);

        if self.document != Some(document) {
            if let Some(previous) = self.document {
                self.provider.remove_document(previous);
            }
            self.document = Some(document);
            self.clear_document_state();
        }

        let Some(service) = self.service.clone() else {
            if self.last_error.is_none() {
                self.last_error = Some(String::from("syntax service is not available"));
            }
            self.session = None;
            self.session_version = None;
            self.clear_highlight();
            return;
        };
        if !service.is_available() {
            self.last_error = Some(String::from("syntax service is no longer active"));
            self.session = None;
            self.session_version = None;
            self.clear_highlight();
            return;
        }

        let resolution = LanguageResolver::new().resolve(&self.runtime, editor.path());
        let language = resolution.as_ref().map(|found| found.id.clone());
        if language != self.language {
            self.session = None;
            self.session_version = None;
            self.language = language;
            self.clear_highlight();
        }

        let Some(resolution) = resolution else {
            self.session = None;
            self.session_version = None;
            self.clear_highlight();
            return;
        };

        let rope_len = editor.rope().len();
        let start = visible_range.start.min(rope_len);
        let end = visible_range.end.clamp(start, rope_len);
        let range = start..end;

        let needs_open = self.session.is_none();
        if needs_open {
            if !self.open_session(&service, &resolution, document, version) {
                return;
            }
        } else if self.session_version != Some(version)
            && !self.try_apply_incremental(editor, document, version)
        {
            self.session = None;
            self.session_version = None;
            if !self.open_session(&service, &resolution, document, version) {
                return;
            }
        }

        if self.range.as_ref() == Some(&range) && self.batch.is_some() {
            return;
        }

        let (Ok(start_u64), Ok(end_u64)) = (u64::try_from(start), u64::try_from(end)) else {
            self.clear_highlight();
            return;
        };
        let result = match self.session.as_mut() {
            Some(session) => session.highlight(version, start_u64..end_u64),
            None => {
                self.clear_highlight();
                return;
            }
        };
        match result {
            Ok(batch) => {
                self.classes = Self::class_map(&batch);
                self.batch = Some(batch);
                self.range = Some(range);
                self.last_error = None;
            }
            Err(error) => {
                self.last_error = Some(error.to_string());
                self.clear_highlight();
            }
        }
    }

    fn spans(
        &self,
        version: Version,
        _line: usize,
        content_start: usize,
        text: &str,
    ) -> Vec<TokenSpan> {
        let Some(batch) = self.batch.as_ref() else {
            return Vec::new();
        };
        if self.session_version != Some(version) {
            return Vec::new();
        }
        TokenSpan::line_spans(batch, &self.classes, content_start, text.len())
    }
}

impl Drop for SyntaxHighlighter {
    fn drop(&mut self) {
        self.session = None;
        let _ = self.runtime.shutdown();
    }
}

use floem_editor_core::register::Clipboard;

/// Clipboard sink used where the core API requires one but Manja exposes no
/// clipboard commands yet.
#[derive(Default)]
pub(super) struct NullClipboard;

impl NullClipboard {
    /// Creates a no-op clipboard.
    pub(super) fn new() -> Self {
        Self
    }

    /// Releases the clipboard; it holds no resources.
    #[allow(dead_code)]
    pub(super) fn destroy(self) {
        let _ = self;
    }
}

impl Clipboard for NullClipboard {
    fn get_string(&mut self) -> Option<String> {
        None
    }

    fn put_string(&mut self, _s: impl AsRef<str>) {}
}

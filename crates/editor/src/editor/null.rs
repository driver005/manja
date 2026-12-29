use floem_editor_core::register::Clipboard;

/// Clipboard sink used where the core API requires one but Manja exposes no
/// clipboard commands yet.
pub(super) struct NullClipboard;

impl Clipboard for NullClipboard {
    fn get_string(&mut self) -> Option<String> {
        None
    }

    fn put_string(&mut self, _s: impl AsRef<str>) {}
}

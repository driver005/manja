use super::*;

pub(super) struct GpuiClipboard<'a, 'b> {
    pub(super) cx: &'a mut Context<'b, Shell>,
}

impl<'a, 'b> GpuiClipboard<'a, 'b> {
    /// Borrows the shell context as a GPUI clipboard backend.
    pub(super) fn new(cx: &'a mut Context<'b, Shell>) -> Self {
        Self { cx }
    }

    /// Drops the borrowed context reference; ownership stays with the shell.
    #[allow(dead_code)]
    pub(super) fn destroy(self) {
        let _ = self;
    }
}

impl ClipboardBackend for GpuiClipboard<'_, '_> {
    fn read_text(&mut self) -> Result<Option<String>, ClipboardError> {
        let Some(item) = self.cx.read_from_clipboard() else {
            return Err(ClipboardError::Unavailable);
        };
        Ok(item.text())
    }

    fn write_text(&mut self, text: &str) -> Result<(), ClipboardError> {
        self.cx
            .write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
        Ok(())
    }
}

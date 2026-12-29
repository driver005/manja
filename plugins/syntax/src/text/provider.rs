use tree_sitter::Node;

use super::{TextSnapshot, TextSnapshotExt};

/// Text provider adapter that lets tree-sitter queries read node text from any
/// [`TextSnapshot`] in chunks without copying the whole document.
pub(crate) struct NodeTextProvider<'a, T: TextSnapshot + ?Sized> {
    pub(super) text: &'a T,
}

impl<'a, T: TextSnapshot + ?Sized> NodeTextProvider<'a, T> {
    /// Creates a node-text provider over `text`.
    pub(crate) const fn new(text: &'a T) -> Self {
        Self { text }
    }

    #[allow(dead_code)]
    /// Releases this borrowed text view.
    pub(crate) const fn destroy(self) {}
}

impl<T: TextSnapshot + ?Sized> tree_sitter::TextProvider<Vec<u8>> for NodeTextProvider<'_, T> {
    type I = std::iter::Once<Vec<u8>>;

    fn text(&mut self, node: Node) -> Self::I {
        std::iter::once(self.text.node_bytes(node))
    }
}

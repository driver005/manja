use super::*;

/// One contiguous text replacement emitted by the editor.
///
/// Offsets use the same conventions as `syntax::ByteEdit`:
/// `start_byte..old_end_byte` is the replaced byte range in the document
/// immediately before this delta, and `start_byte..new_end_byte` is the
/// replacement range in the resulting document. `inserted` contains the
/// replacement bytes (empty for a deletion). `version` is the document
/// [`Version`] after this delta was applied.
///
/// For a single edit revision that contains several disjoint replacements,
/// all emitted deltas share the same `version`, are ordered by ascending
/// `start_byte`, and their offsets refer to the document state before that
/// revision. A later revision's offsets refer to the document after all
/// earlier revisions' deltas have been applied.
///
/// The inserted text is a persistent rope slice that shares structure with
/// the editor's document where possible, so recording a delta does not copy
/// the document or the full inserted text.
#[derive(Clone, Debug)]
pub struct EditDelta {
    /// Start byte of the replacement in the old text.
    pub start_byte: usize,
    /// End byte (exclusive) of the replaced region in the old text.
    pub old_end_byte: usize,
    /// End byte (exclusive) of the replacement in the new text.
    pub new_end_byte: usize,
    /// Replacement text inserted at [`EditDelta::start_byte`], empty for a
    /// pure deletion.
    pub inserted: Rope,
    /// Document version after this delta was applied.
    pub version: Version,
}

impl EditDelta {
    /// Creates an edit delta.
    pub fn new(
        start_byte: usize,
        old_end_byte: usize,
        new_end_byte: usize,
        inserted: Rope,
        version: Version,
    ) -> Self {
        Self {
            start_byte,
            old_end_byte,
            new_end_byte,
            inserted,
            version,
        }
    }

    /// Releases the retained inserted-text rope slice.
    pub fn destroy(self) {
        let Self { inserted, .. } = self;
        drop(inserted);
    }

    /// Number of old bytes removed by this delta.
    pub fn removed_len(&self) -> usize {
        self.old_end_byte.saturating_sub(self.start_byte)
    }

    /// Number of new bytes inserted by this delta.
    pub fn inserted_len(&self) -> usize {
        self.new_end_byte.saturating_sub(self.start_byte)
    }

    /// The replaced byte range in the old text.
    pub fn old_range(&self) -> TextRange {
        TextRange::new(self.start_byte, self.old_end_byte)
    }

    /// The replacement byte range in the new text.
    pub fn new_range(&self) -> TextRange {
        TextRange::new(self.start_byte, self.new_end_byte)
    }

    /// Returns the inserted text as a borrowed or owned string.
    pub fn inserted_text(&self) -> Cow<'_, str> {
        self.inserted.slice_to_cow(0..self.inserted.len())
    }

    /// Returns `true` for a pure insertion (`removed_len() == 0`).
    pub fn is_insert(&self) -> bool {
        self.removed_len() == 0 && self.inserted_len() > 0
    }

    /// Returns `true` for a pure deletion (`inserted_len() == 0`).
    pub fn is_delete(&self) -> bool {
        self.inserted_len() == 0 && self.removed_len() > 0
    }

    /// Returns `true` for a replacement that both removes and inserts bytes.
    pub fn is_replace(&self) -> bool {
        self.removed_len() > 0 && self.inserted_len() > 0
    }

    /// Returns `true` when the delta changes no bytes.
    pub fn is_empty(&self) -> bool {
        self.removed_len() == 0 && self.inserted_len() == 0
    }
}

impl PartialEq for EditDelta {
    fn eq(&self, other: &Self) -> bool {
        self.start_byte == other.start_byte
            && self.old_end_byte == other.old_end_byte
            && self.new_end_byte == other.new_end_byte
            && self.version == other.version
            && self.inserted_text() == other.inserted_text()
    }
}

impl Eq for EditDelta {}

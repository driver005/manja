use super::*;

/// Cheap persistent snapshot of the document rope and its version.
///
/// Cloning a [`TextSnapshot`] clones the rope's thread-safe reference-counted
/// tree, not the text bytes. A syntax service can keep the snapshot on a
/// worker thread while the editor continues editing.
#[derive(Clone)]
pub struct TextSnapshot {
    pub(super) rope: Rope,
    pub(super) version: Version,
}

impl TextSnapshot {
    pub(crate) fn new(rope: Rope, version: Version) -> Self {
        Self { rope, version }
    }

    /// Releases the snapshot's rope reference.
    pub fn destroy(self) {
        let Self { rope, .. } = self;
        drop(rope);
    }

    /// Returns the version this snapshot was taken at.
    pub const fn version(&self) -> Version {
        self.version
    }

    /// Returns the authoritative rope for this version.
    pub fn rope(&self) -> &Rope {
        &self.rope
    }

    /// Consumes the snapshot and returns the rope.
    pub fn into_rope(self) -> Rope {
        self.rope
    }

    /// Returns the text length in bytes.
    pub fn len(&self) -> usize {
        self.rope.len()
    }

    /// Returns whether the snapshot text is empty.
    pub fn is_empty(&self) -> bool {
        self.rope.is_empty()
    }
}

impl fmt::Debug for TextSnapshot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TextSnapshot")
            .field("version", &self.version)
            .field("len", &self.rope.len())
            .finish()
    }
}

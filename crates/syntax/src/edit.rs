use crate::SyntaxError;
use crate::text::{LineColumn, TextSnapshot};

/// A byte-only description of a single replacement.
///
/// Byte offsets describe the old text (`start_byte..old_end_byte`) and the new
/// text (`start_byte..new_end_byte`). Use [`TextEdit::from_byte_edit`] or
/// [`crate::SyntaxSession::apply_byte_edit`] when both the old and new text
/// snapshots are available so tree-sitter row/column positions can be derived.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ByteEdit {
    /// Start byte of the replaced region, unchanged by the edit.
    pub start_byte: usize,
    /// End byte of the replaced region in the old text.
    pub old_end_byte: usize,
    /// End byte of the replacement in the new text.
    pub new_end_byte: usize,
}

impl ByteEdit {
    /// Creates a replacement edit.
    pub const fn new(start_byte: usize, old_end_byte: usize, new_end_byte: usize) -> Self {
        Self {
            start_byte,
            old_end_byte,
            new_end_byte,
        }
    }

    /// Creates an insertion of `inserted_len` bytes at `offset`.
    pub const fn insert(offset: usize, inserted_len: usize) -> Self {
        Self::new(offset, offset, offset + inserted_len)
    }

    /// Creates a deletion of `deleted_len` bytes starting at `start`.
    pub const fn delete(start: usize, deleted_len: usize) -> Self {
        Self::new(start, start + deleted_len, start)
    }

    /// Creates a replacement of `old_len` bytes with `new_len` bytes.
    pub const fn replace(start: usize, old_len: usize, new_len: usize) -> Self {
        Self::new(start, start + old_len, start + new_len)
    }

    /// Validates the byte ordering and returns the expected new text length.
    pub fn validate(&self, old_len: usize) -> Result<usize, SyntaxError> {
        if self.start_byte > self.old_end_byte {
            return Err(SyntaxError::InvalidEdit(format!(
                "edit start {} is after old end {}",
                self.start_byte, self.old_end_byte
            )));
        }
        if self.old_end_byte > old_len {
            return Err(SyntaxError::InvalidEdit(format!(
                "edit old end {} exceeds text length {old_len}",
                self.old_end_byte
            )));
        }
        if self.new_end_byte < self.start_byte {
            return Err(SyntaxError::InvalidEdit(format!(
                "edit new end {} is before start {}",
                self.new_end_byte, self.start_byte
            )));
        }
        Ok(old_len - (self.old_end_byte - self.start_byte) + (self.new_end_byte - self.start_byte))
    }
}

/// A complete tree-sitter-compatible edit with byte offsets and line/column
/// positions in the old and new text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextEdit {
    /// Start byte in both old and new text.
    pub start_byte: usize,
    /// End byte of replaced text in the old text.
    pub old_end_byte: usize,
    /// End byte of replacement text in the new text.
    pub new_end_byte: usize,
    /// Line/column position of `start_byte`.
    pub start_position: LineColumn,
    /// Line/column position of `old_end_byte` in the old text.
    pub old_end_position: LineColumn,
    /// Line/column position of `new_end_byte` in the new text.
    pub new_end_position: LineColumn,
}

impl TextEdit {
    /// Derives positions for a byte edit from old and new text snapshots.
    ///
    /// The caller must keep the pre-edit snapshot available for the duration
    /// of this call. No copy of either document is retained.
    pub fn from_byte_edit(
        edit: ByteEdit,
        old_text: &(impl TextSnapshot + ?Sized),
        new_text: &(impl TextSnapshot + ?Sized),
    ) -> Result<Self, SyntaxError> {
        let expected_new_len = edit.validate(old_text.len())?;
        if expected_new_len != new_text.len() {
            return Err(SyntaxError::InvalidEdit(format!(
                "edit implies new length {expected_new_len}, but new text has length {}",
                new_text.len()
            )));
        }
        if !old_text.is_char_boundary(edit.start_byte)
            || !old_text.is_char_boundary(edit.old_end_byte)
            || !new_text.is_char_boundary(edit.start_byte)
            || !new_text.is_char_boundary(edit.new_end_byte)
        {
            return Err(SyntaxError::InvalidEdit(
                "edit offsets do not fall on UTF-8 character boundaries".into(),
            ));
        }
        let start_position = old_text.point_at(edit.start_byte);
        let old_end_position = old_text.point_at(edit.old_end_byte);
        let new_end_position = new_text.point_at(edit.new_end_byte);
        if start_position > old_end_position {
            return Err(SyntaxError::InvalidEdit(
                "edit start position is after old end position".into(),
            ));
        }
        Ok(Self {
            start_byte: edit.start_byte,
            old_end_byte: edit.old_end_byte,
            new_end_byte: edit.new_end_byte,
            start_position,
            old_end_position,
            new_end_position,
        })
    }

    pub(crate) fn to_input_edit(self) -> tree_sitter::InputEdit {
        tree_sitter::InputEdit {
            start_byte: self.start_byte,
            old_end_byte: self.old_end_byte,
            new_end_byte: self.new_end_byte,
            start_position: self.start_position.to_point(),
            old_end_position: self.old_end_position.to_point(),
            new_end_position: self.new_end_position.to_point(),
        }
    }

    /// Validates this edit against the old text length and the new text
    /// snapshot.
    pub(crate) fn validate_against(
        &self,
        old_len: usize,
        new_text: &(impl TextSnapshot + ?Sized),
    ) -> Result<(), SyntaxError> {
        let byte_edit = ByteEdit::new(self.start_byte, self.old_end_byte, self.new_end_byte);
        let expected_new_len = byte_edit.validate(old_len)?;
        if expected_new_len != new_text.len() {
            return Err(SyntaxError::TextLengthMismatch {
                expected: expected_new_len,
                actual: new_text.len(),
            });
        }
        if !new_text.is_char_boundary(self.start_byte)
            || !new_text.is_char_boundary(self.new_end_byte)
        {
            return Err(SyntaxError::InvalidEdit(
                "edit offsets do not fall on UTF-8 character boundaries in new text".into(),
            ));
        }
        if self.start_position > self.old_end_position
            || self.start_position > self.new_end_position
        {
            return Err(SyntaxError::InvalidEdit(
                "edit positions are not monotonic".into(),
            ));
        }
        if new_text.point_at(self.start_byte) != self.start_position
            || new_text.point_at(self.new_end_byte) != self.new_end_position
        {
            return Err(SyntaxError::InvalidEdit(
                "edit positions do not match the new text snapshot".into(),
            ));
        }
        Ok(())
    }
}

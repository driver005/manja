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

pub use text_edit::TextEdit;
mod text_edit;

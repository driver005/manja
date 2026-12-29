use std::borrow::Cow;
use std::ops::Range;
use std::sync::Arc;

use abi::ManjaLanguageDescriptorV1;
use tree_sitter::{Parser, Tree};

use crate::SyntaxError;
use crate::edit::{ByteEdit, TextEdit};
use crate::folds::{IndentationFolds, OutlineExtractor};
use crate::highlight::HighlightBuilder;
use crate::runtime::{EmptyResolver, LanguageRuntime, RuntimeResolver};
use crate::snapshot::{HighlightSet, SnapshotOptions, SyntaxSnapshot};
use crate::text::{TextSnapshot, TextSnapshotExt};

pub use state::SyntaxSession;
mod state;
pub use service::SyntaxService;
mod service;

/// Streaming tree-sitter parser helper.
pub(crate) struct ParserDriver;

impl ParserDriver {
    #[allow(dead_code)]
    /// Creates a stateless parser driver.
    pub(crate) const fn new() -> Self {
        Self
    }

    #[allow(dead_code)]
    /// Releases this stateless parser driver.
    pub(crate) const fn destroy(self) {}

    /// Parses `text` in bounded chunks using tree-sitter's streaming input
    /// callback. No full document copy is materialized for parsing.
    pub(crate) fn parse<'a, T: TextSnapshot + ?Sized>(
        parser: &mut Parser,
        text: &'a T,
        old_tree: Option<&Tree>,
    ) -> Option<Tree> {
        let len = text.len();
        parser.parse_with_options(
            &mut |offset, _| -> Cow<'a, [u8]> {
                if offset >= len || !text.is_char_boundary(offset) {
                    return Cow::Borrowed(&[]);
                }
                let mut end = (offset + Self::PARSE_CHUNK_BYTES).min(len);
                while end > offset && !text.is_char_boundary(end) {
                    end -= 1;
                }
                if end <= offset {
                    return Cow::Borrowed(&[]);
                }
                match text.slice_to_cow(offset..end) {
                    Cow::Borrowed(slice) => Cow::Borrowed(slice.as_bytes()),
                    Cow::Owned(string) => Cow::Owned(string.into_bytes()),
                }
            },
            old_tree,
            None,
        )
    }
}

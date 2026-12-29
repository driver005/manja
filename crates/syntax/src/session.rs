use std::borrow::Cow;
use std::ops::Range;
use std::sync::Arc;

use tree_sitter::{Parser, Tree};
use wrapper::ManjaLanguageDescriptorV1;

use crate::SyntaxError;
use crate::edit::{ByteEdit, TextEdit};
use crate::folds::{IndentationFolds, OutlineExtractor};
use crate::highlight::HighlightBuilder;
use crate::runtime::{EmptyResolver, LanguageRuntime, RuntimeResolver};
use crate::snapshot::{HighlightSet, SnapshotOptions, SyntaxSnapshot};
use crate::text::{TextSnapshot, TextSnapshotExt};

/// Streaming tree-sitter parser helper.
pub(crate) struct ParserDriver;

impl ParserDriver {
    const PARSE_CHUNK_BYTES: usize = 4096;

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

/// Incremental parsing/highlighting session for one document and language.
///
/// The session owns only tree-sitter state and the caller-provided
/// version/length; it never stores document text. The pure-Rust API takes any
/// [`TextSnapshot`]; the FFI plugin service supplies a host-backed snapshot
/// that reads document bytes through the host callbacks.
pub struct SyntaxSession {
    runtime: Arc<LanguageRuntime>,
    resolver: Arc<dyn RuntimeResolver>,
    parser: Parser,
    version: u64,
    text_len: usize,
    tree: Tree,
}

impl std::fmt::Debug for SyntaxSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SyntaxSession")
            .field("language_id", &self.runtime.id)
            .field("version", &self.version)
            .field("text_len", &self.text_len)
            .field("has_errors", &self.tree.root_node().has_error())
            .finish()
    }
}

impl SyntaxSession {
    /// Opens a session from a host-compatible language descriptor and performs
    /// an initial parse of `text` at caller-supplied `version`.
    ///
    /// This pure-Rust entry point compiles the descriptor's queries but has no
    /// host registry, so injection queries are not resolved. Use the FFI
    /// service when injections must resolve through the host.
    pub fn from_descriptor(
        descriptor: &ManjaLanguageDescriptorV1,
        version: u64,
        text: &(impl TextSnapshot + ?Sized),
    ) -> Result<Self, SyntaxError> {
        let runtime = Arc::new(LanguageRuntime::from_descriptor(descriptor)?);
        let resolver: Arc<dyn RuntimeResolver> = Arc::new(EmptyResolver);
        Self::from_runtime(runtime, resolver, version, text)
    }

    /// Opens a session from an already compiled runtime and resolver.
    pub(crate) fn from_runtime(
        runtime: Arc<LanguageRuntime>,
        resolver: Arc<dyn RuntimeResolver>,
        version: u64,
        text: &(impl TextSnapshot + ?Sized),
    ) -> Result<Self, SyntaxError> {
        let mut parser = Parser::new();
        parser.set_language(&runtime.language).map_err(|error| {
            SyntaxError::GrammarUnavailable {
                language: runtime.id.clone(),
                message: format!("{error:?}"),
            }
        })?;
        let tree = ParserDriver::parse(&mut parser, text, None).ok_or(SyntaxError::ParseFailed)?;
        Ok(Self {
            runtime,
            resolver,
            parser,
            version,
            text_len: text.len(),
            tree,
        })
    }

    /// Canonical language identifier.
    pub fn language_id(&self) -> &str {
        &self.runtime.id
    }

    /// Current document version carried by the session.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// Document length in bytes expected at [`Self::version`].
    pub fn text_len(&self) -> usize {
        self.text_len
    }

    /// Current parse tree. Malformed input still produces a tree with error
    /// nodes; inspect `root_node().has_error()` or [`Self::has_errors`].
    pub fn tree(&self) -> &Tree {
        &self.tree
    }

    /// True when the current tree contains error or missing nodes.
    pub fn has_errors(&self) -> bool {
        self.tree.root_node().has_error()
    }

    /// Records that the session's tree no longer matches `version` and must be
    /// reparsed from the host before highlighting.
    pub(crate) fn mark_dirty(&mut self, version: u64, text_len: usize) {
        self.version = version;
        self.text_len = text_len;
    }

    /// Reparses the full document from scratch at `version`, discarding the
    /// previous tree.
    pub(crate) fn reparse_document(
        &mut self,
        version: u64,
        text: &(impl TextSnapshot + ?Sized),
    ) -> Result<(), SyntaxError> {
        let tree =
            ParserDriver::parse(&mut self.parser, text, None).ok_or(SyntaxError::ParseFailed)?;
        self.version = version;
        self.text_len = text.len();
        self.tree = tree;
        Ok(())
    }

    /// Applies an incremental edit to the current tree and reparses `text`.
    ///
    /// `version` must be strictly greater than the session's current version;
    /// otherwise [`SyntaxError::StaleVersion`] is returned and state is left
    /// unchanged. `text` is the post-edit snapshot and must match the edit's
    /// byte range and positions.
    pub fn apply_edit(
        &mut self,
        version: u64,
        edit: &TextEdit,
        text: &(impl TextSnapshot + ?Sized),
    ) -> Result<(), SyntaxError> {
        if version <= self.version {
            return Err(SyntaxError::StaleVersion {
                current: self.version,
                requested: version,
            });
        }
        edit.validate_against(self.text_len, text)?;

        let input_edit = edit.to_input_edit();
        let mut old_tree = self.tree.clone();
        old_tree.edit(&input_edit);
        let Some(tree) = ParserDriver::parse(&mut self.parser, text, Some(&old_tree)) else {
            return Err(SyntaxError::ParseFailed);
        };

        self.version = version;
        self.text_len = text.len();
        self.tree = tree;
        Ok(())
    }

    /// Convenience wrapper that derives tree-sitter positions from `old_text`
    /// and `new_text` before calling [`Self::apply_edit`].
    ///
    /// Both persistent rope snapshots are cheap to retain across an edit; no
    /// copy is stored in the session.
    pub fn apply_byte_edit(
        &mut self,
        version: u64,
        edit: ByteEdit,
        old_text: &(impl TextSnapshot + ?Sized),
        new_text: &(impl TextSnapshot + ?Sized),
    ) -> Result<(), SyntaxError> {
        if version <= self.version {
            return Err(SyntaxError::StaleVersion {
                current: self.version,
                requested: version,
            });
        }
        if old_text.len() != self.text_len {
            return Err(SyntaxError::TextLengthMismatch {
                expected: self.text_len,
                actual: old_text.len(),
            });
        }
        let edit = TextEdit::from_byte_edit(edit, old_text, new_text)?;
        self.apply_edit(version, &edit, new_text)
    }

    /// Computes highlights for `range` at the session's current tree and
    /// version. Used by the FFI service directly.
    pub(crate) fn highlights_in(
        &self,
        text: &(impl TextSnapshot + ?Sized),
        range: Range<usize>,
    ) -> Result<HighlightSet, SyntaxError> {
        if text.len() != self.text_len {
            return Err(SyntaxError::TextLengthMismatch {
                expected: self.text_len,
                actual: text.len(),
            });
        }
        text.validate_range(&range)?;
        HighlightBuilder::collect(
            self.runtime.as_ref(),
            &self.tree,
            text,
            range,
            self.resolver.as_ref(),
        )
    }

    /// Builds an immutable snapshot at the session's current version.
    ///
    /// Highlights (including injections), folds, and outline are computed from
    /// the current tree and `text` without storing either. Use
    /// [`SnapshotOptions::visible`] for large files and query other regions
    /// later with [`SyntaxSnapshot::highlights_in`].
    pub fn snapshot(
        &self,
        text: &(impl TextSnapshot + ?Sized),
        options: SnapshotOptions,
    ) -> Result<SyntaxSnapshot, SyntaxError> {
        if text.len() != self.text_len {
            return Err(SyntaxError::TextLengthMismatch {
                expected: self.text_len,
                actual: text.len(),
            });
        }
        let range = options.highlight_range.clone().unwrap_or(0..text.len());
        text.validate_range(&range)?;
        let highlights = HighlightBuilder::collect(
            self.runtime.as_ref(),
            &self.tree,
            text,
            range,
            self.resolver.as_ref(),
        )?;
        let folds = if options.folds {
            IndentationFolds::compute(text)
        } else {
            Vec::new()
        };
        let outline = if options.outline {
            OutlineExtractor::tags(self.runtime.as_ref(), &self.tree, text)
        } else {
            Vec::new()
        };
        Ok(SyntaxSnapshot::new(
            self.version,
            self.runtime.id.clone(),
            self.text_len,
            Arc::clone(&self.runtime),
            Arc::clone(&self.resolver),
            self.tree.clone(),
            highlights,
            folds,
            outline,
        ))
    }

    /// Like [`Self::snapshot`], but rejects results/requests whose version
    /// does not equal the session's current version.
    pub fn snapshot_at(
        &self,
        version: u64,
        text: &(impl TextSnapshot + ?Sized),
        options: SnapshotOptions,
    ) -> Result<SyntaxSnapshot, SyntaxError> {
        if version != self.version {
            return Err(SyntaxError::StaleVersion {
                current: self.version,
                requested: version,
            });
        }
        self.snapshot(text, options)
    }

    /// Convenience snapshot that highlights the whole document and computes
    /// folds and outline.
    pub fn full_snapshot(
        &self,
        text: &(impl TextSnapshot + ?Sized),
    ) -> Result<SyntaxSnapshot, SyntaxError> {
        self.snapshot(text, SnapshotOptions::full())
    }

    /// Convenience snapshot highlighting only `range`.
    pub fn visible_snapshot(
        &self,
        text: &(impl TextSnapshot + ?Sized),
        range: Range<usize>,
    ) -> Result<SyntaxSnapshot, SyntaxError> {
        self.snapshot(text, SnapshotOptions::visible(range))
    }

    /// Highlights the current document through the query walker over a
    /// contiguous `&str` input.
    pub fn highlight_contiguous(&self, text: &str) -> Result<HighlightSet, SyntaxError> {
        if text.len() != self.text_len {
            return Err(SyntaxError::TextLengthMismatch {
                expected: self.text_len,
                actual: text.len(),
            });
        }
        HighlightBuilder::collect(
            self.runtime.as_ref(),
            &self.tree,
            text,
            0..text.len(),
            self.resolver.as_ref(),
        )
    }
}

/// Stateless pure-Rust entry point for opening syntax sessions from a host
/// language descriptor.
#[derive(Debug, Clone, Copy, Default)]
pub struct SyntaxService;

impl SyntaxService {
    /// Creates a syntax service.
    pub fn new() -> Self {
        Self
    }

    /// Opens a session from a host-compatible language descriptor; see
    /// [`SyntaxSession::from_descriptor`].
    pub fn open(
        &self,
        descriptor: &ManjaLanguageDescriptorV1,
        version: u64,
        text: &(impl TextSnapshot + ?Sized),
    ) -> Result<SyntaxSession, SyntaxError> {
        SyntaxSession::from_descriptor(descriptor, version, text)
    }
}

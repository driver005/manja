use std::borrow::Cow;
use std::ops::Range;
use std::path::Path;

use manja_languages::LanguageDefinition;
use tree_sitter::{Parser, Tree};

use crate::SyntaxError;
use crate::edit::{ByteEdit, TextEdit};
use crate::folds::{indentation_folds, tags_outline};
use crate::highlight::{collect_highlights, highlight_contiguous};
use crate::runtime::{LanguageRuntime, runtime_for};
use crate::snapshot::{HighlightSet, SnapshotOptions, SyntaxSnapshot};
use crate::text::{TextSnapshot, validate_range};

const PARSE_CHUNK_BYTES: usize = 4096;

/// Parses `text` in bounded chunks using tree-sitter's streaming input
/// callback. No full document copy is materialized for parsing.
pub(crate) fn parse_with_snapshot<'a, T: TextSnapshot + ?Sized>(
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
            let mut end = (offset + PARSE_CHUNK_BYTES).min(len);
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

/// Incremental parsing/highlighting session for one document and language.
///
/// The session owns only tree-sitter state and the caller-provided version/length;
/// it never stores document text. Feed it the editor's `floem_rope::Rope` (or
/// any [`TextSnapshot`]) directly. Callers are expected to move or own a
/// session on a worker thread; it is `Send` and `Sync`, but mutation methods
/// require `&mut self`.
pub struct SyntaxSession {
    runtime: &'static LanguageRuntime,
    parser: Parser,
    version: u64,
    text_len: usize,
    tree: Tree,
}

impl std::fmt::Debug for SyntaxSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SyntaxSession")
            .field("language_id", &self.runtime.definition.id)
            .field("version", &self.version)
            .field("text_len", &self.text_len)
            .field("has_errors", &self.tree.root_node().has_error())
            .finish()
    }
}

impl SyntaxSession {
    /// Opens a session for `language` and performs an initial parse of `text`
    /// at caller-supplied `version`.
    ///
    /// Returns [`SyntaxError::UnknownLanguage`] for identifiers not in the
    /// built-in registry and [`SyntaxError::GrammarUnavailable`] when the
    /// matching grammar feature was disabled.
    pub fn open(
        language: &str,
        version: u64,
        text: &(impl TextSnapshot + ?Sized),
    ) -> Result<Self, SyntaxError> {
        let runtime = runtime_for(language)?;
        let mut parser = Parser::new();
        parser
            .set_language(&runtime.language)
            .map_err(|error| SyntaxError::Query {
                language: runtime.definition.id,
                kind: "language",
                message: format!("{error:?}"),
            })?;
        let tree = parse_with_snapshot(&mut parser, text, None).ok_or(SyntaxError::ParseFailed)?;
        Ok(Self {
            runtime,
            parser,
            version,
            text_len: text.len(),
            tree,
        })
    }

    /// Canonical language identifier.
    pub fn language_id(&self) -> &'static str {
        self.runtime.definition.id
    }

    /// The language definition backing this session.
    pub fn language_definition(&self) -> &'static LanguageDefinition {
        self.runtime.definition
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
        let Some(tree) = parse_with_snapshot(&mut self.parser, text, Some(&old_tree)) else {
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
        validate_range(&range, text)?;
        let highlights = collect_highlights(self.runtime, &self.tree, text, range)?;
        let folds = if options.folds {
            indentation_folds(text)
        } else {
            Vec::new()
        };
        let outline = if options.outline {
            tags_outline(self.runtime, &self.tree, text)
        } else {
            Vec::new()
        };
        Ok(SyntaxSnapshot::new(
            self.version,
            self.runtime.definition.id,
            self.text_len,
            self.runtime,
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

    /// Highlights the current document with `tree-sitter-highlight`'s
    /// `Highlighter` (full document, contiguous text, locals + injections).
    pub fn highlight_contiguous(&self, text: &str) -> Result<HighlightSet, SyntaxError> {
        if text.len() != self.text_len {
            return Err(SyntaxError::TextLengthMismatch {
                expected: self.text_len,
                actual: text.len(),
            });
        }
        highlight_contiguous(self.runtime, text)
    }
}

/// Stateless entry point for opening syntax sessions and resolving languages.
#[derive(Debug, Clone, Copy, Default)]
pub struct SyntaxService;

impl SyntaxService {
    /// Creates a syntax service.
    pub fn new() -> Self {
        Self
    }

    /// Opens a session; see [`SyntaxSession::open`].
    pub fn open(
        &self,
        language: &str,
        version: u64,
        text: &(impl TextSnapshot + ?Sized),
    ) -> Result<SyntaxSession, SyntaxError> {
        SyntaxSession::open(language, version, text)
    }

    /// Returns true if `language` has a compiled grammar in this build.
    pub fn supports_language(&self, language: &str) -> bool {
        runtime_for(language).is_ok()
    }

    /// Detects a built-in language from a file path.
    pub fn detect_language(&self, path: impl AsRef<Path>) -> Option<&'static LanguageDefinition> {
        manja_languages::detect_language(path)
    }

    /// Highlights contiguous text through `tree-sitter-highlight`'s
    /// `Highlighter` without creating a session.
    pub fn highlight_contiguous(
        &self,
        language: &str,
        text: &str,
    ) -> Result<HighlightSet, SyntaxError> {
        let runtime = runtime_for(language)?;
        highlight_contiguous(runtime, text)
    }
}

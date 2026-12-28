//! Independent incremental tree-sitter parsing and highlighting service.
//!
//! `manja-syntax` has no GPUI, editor, or UI dependencies. It consumes a
//! read-only [`TextSnapshot`] (implemented for `floem_rope::Rope`, `str`, and
//! `String`), keeps only parse trees and caller versions, and returns immutable
//! [`SyntaxSnapshot`] values containing byte-range highlight spans with
//! semantic names (never colors), indentation folds, and optional outline
//! entries.
//!
//! # Editor integration sketch
//!
//! ```no_run
//! use floem_rope::Rope;
//! use manja_syntax::{ByteEdit, SnapshotOptions, SyntaxService};
//!
//! let mut rope = Rope::from("fn main() {}\n");
//! let mut session = SyntaxService::new()
//!     .open("rust", 1, &rope)
//!     .expect("rust grammar available");
//!
//! let old = rope.clone();
//! rope.edit(12..12, "\n    let x = 1;");
//! session
//!     .apply_byte_edit(2, ByteEdit::insert(12, 15), &old, &rope)
//!     .expect("valid edit");
//!
//! let visible = 0..rope.len();
//! let snapshot = session
//!     .snapshot(&rope, SnapshotOptions::visible(visible))
//!     .expect("snapshot");
//! for span in snapshot.highlights().spans() {
//!     let _name = snapshot.highlight_name(span.highlight);
//! }
//! ```
//!
//! # Threading
//!
//! [`SyntaxSession`], [`SyntaxSnapshot`], [`HighlightSet`], and
//! [`SyntaxService`] are `Send + Sync`. Snapshots are immutable and cheap to
//! clone (`Arc`). The UI thread can hold a snapshot while a worker parses a
//! newer version, then discard worker results whose
//! [`SyntaxSnapshot::version`] does not match the document version (or reject
//! them up front with [`SyntaxSession::snapshot_at`]).
//!
//! # Limitations
//!
//! * `tree-sitter-highlight`'s `Highlighter` requires one contiguous `&[u8]`
//!   source and reparses the document. The rope-backed snapshot path therefore
//!   walks the compiled highlight/injection queries over the session's
//!   already-parsed tree using a chunked text provider, and supports
//!   injections, injection language properties, content ranges, and combined
//!   injections. Locals are configured on `HighlightConfiguration` and fully
//!   applied only on the contiguous [`SyntaxSnapshot::highlight_contiguous`]
//!   path.
//! * `tree-sitter-highlight` cannot restrict highlighting to a visible byte
//!   range; [`SyntaxSnapshot::highlights_in`] and
//!   [`SnapshotOptions::visible`] use tree-sitter query byte ranges on the
//!   stored tree instead.
//! * Folds are indentation-based rather than grammar-specific. Outline entries
//!   come from bundled `tags.scm` files where present.
//! * The contiguous `Highlighter` path maps captures through the canonical
//!   `tree-sitter-highlight` name list, so non-standard capture names (such as
//!   Markdown's `text.title`) are only available from the snapshot query path.
//! * `SyntaxSnapshot::highlights_in` trusts that the supplied text snapshot
//!   belongs to the same document version as the snapshot; it validates only
//!   the byte length.

mod edit;
mod error;
mod folds;
mod grammar;
mod highlight;
mod runtime;
mod session;
mod snapshot;
mod text;

pub use edit::{ByteEdit, TextEdit};
pub use error::SyntaxError;
pub use grammar::available_grammar_keys;
pub use session::{SyntaxService, SyntaxSession};
pub use snapshot::{
    FoldRegion, HighlightId, HighlightSet, HighlightSpan, OutlineItem, SnapshotOptions,
    SyntaxSnapshot,
};
pub use text::{LineColumn, TextSnapshot};

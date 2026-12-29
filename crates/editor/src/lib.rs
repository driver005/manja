//! UI-independent editing layer for Manja.
//!
//! `editor` wraps the text, cursor, selection, command, and undo logic of
//! `floem-editor-core` 0.3.0 behind Manja-owned types. It has no GPUI, Floem UI,
//! styling, syntax, or plugin-host dependency.
//!
//! # Ownership boundary
//!
//! - Public values ([`Editor`], [`Command`], [`Mode`], [`Motion`],
//!   [`DisplayLine`], [`SelectionInfo`], ...) are defined by this crate.
//! - Floem's `Buffer`, `Cursor`, `Selection`, `Register`, command enums, and
//!   edit helpers live only in private fields and private adapters.
//! - [`Rope`] is re-exported because syntax services need to share the exact
//!   persistent rope type without copying the document. [`TextSnapshot`] pairs
//!   a reference-counted rope clone with a monotonic [`Version`].
//!
//! # Rendering
//!
//! Query [`Editor::visible_lines`] with a [`Viewport`] for the logical lines in
//! view, or [`Editor::line`] for one line. [`DisplayLine::text`] excludes the
//! line ending; [`DisplayLine::full_range`] includes it. The layer does not do
//! soft wrapping or folding, so a display line maps one-to-one to a logical
//! line.
//!
//! # Syntax handoff
//!
//! Call [`Editor::snapshot`] to get a [`TextSnapshot`]. Its
//! [`TextSnapshot::rope`] is the authoritative `Rope` at
//! [`TextSnapshot::version`]. The version increases on every text edit, undo,
//! and redo; callers must discard syntax results whose version is older than
//! the current [`Editor::version`].
//!
//! # Example
//!
//! ```
//! use editor::{Command, Editor, Mode, Motion, Viewport};
//!
//! let mut editor = Editor::new("hello");
//! assert_eq!(editor.mode(), Mode::Normal);
//!
//! editor.set_mode(Mode::Insert);
//! editor.move_cursor(Motion::DocumentEnd, 1, false);
//! editor.insert_text("!");
//! assert_eq!(editor.text(), "hello!");
//!
//! editor.set_mode(Mode::Normal);
//! let before = editor.version();
//! editor.move_cursor(Motion::LineStart, 1, false);
//! assert_eq!(editor.cursor_offset(), 0);
//! assert_eq!(editor.version(), before, "movement does not edit text");
//!
//! let command = Command::Move {
//!     motion: Motion::DocumentEnd,
//!     count: 1,
//!     extend: false,
//! };
//! editor.execute(command);
//! let rows = editor.visible_lines(Viewport::new(0, 10));
//! assert_eq!(rows.len(), 1);
//! assert_eq!(rows[0].text, "hello!");
//! ```

mod consts;
mod editor;
mod error;
mod history;
mod search;
mod types;

pub use editor::Editor;
pub use error::{EditDeltaError, EditorError, StaleSearchMatch};
/// Persistent rope type shared with the Floem editor core and syntax layer.
///
/// This is a re-export of `floem_editor_core::rope::Rope`
/// (`floem_rope::Rope`), not a Manja copy.
pub use floem_editor_core::rope::Rope;
pub use search::SearchMatches;
pub use types::{
    Command, CommandResult, DisplayLine, DocumentId, EditDelta, LineEnding, Mode, Motion,
    SearchMatch, SearchOptions, SelectionInfo, TextPosition, TextRange, TextSnapshot, Version,
    Viewport, VisualMode,
};

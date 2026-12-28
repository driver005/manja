# manja-editor

UI-independent editing kernel for Manja. Wraps `floem-editor-core` 0.3.0
behind Manja-owned types with no GPUI, Floem UI, syntax, or plugin dependency.
See [UPSTREAM.md](UPSTREAM.md) for provenance, licenses, and core API notes.

## Quick use

```rust
use manja_editor::{Command, Editor, Mode, Motion, Viewport};

let mut editor = Editor::new("hello");
editor.set_mode(Mode::Insert);
editor.move_cursor(Motion::DocumentEnd, 1, false);
editor.insert_text("!");
editor.set_mode(Mode::Normal);
editor.execute(Command::Move {
    motion: Motion::LineStart,
    count: 1,
    extend: false,
});
assert_eq!(editor.text(), "hello!");
```

## Rendering lines

```rust
use manja_editor::{Editor, Viewport};

let editor = Editor::new("one\ntwo\nthree");
for row in editor.visible_lines(Viewport::new(0, 2)) {
    // row.text excludes the line ending; row.text is Cow<'_, str>
    println!("{}: {}", row.line, row.text);
}
```

`Editor::line(index)` returns one `DisplayLine`. There is no soft wrap or
folding in this layer; display lines are logical lines. Each `DisplayLine` has
`text` (line ending stripped), `range` (content bytes), `full_range` (including
the line ending when present), and `has_line_ending`.

## Syntax handoff

`Editor::snapshot()` returns a `TextSnapshot` containing a cheap, persistent
`Rope` clone and the document `Version`. The version increments on every text
edit, undo, and redo. Callers discard syntax results with an older version.

```rust
use manja_editor::Editor;

let editor = Editor::new("fn main() {}");
let snapshot = editor.snapshot();
let version = snapshot.version();
let rope = snapshot.rope(); // same floem_rope::Rope type used by the core
assert_eq!(version, 0);
assert_eq!(rope.len(), 12);
```

## Editing API

- Construction/save: `Editor::new`, `Editor::open_file`, `Editor::save`,
  `Editor::save_to`, `Editor::text`, `Editor::rope`, `Editor::snapshot`.
- Text input: `insert_text`, `insert_newline`, `insert_tab`, `backspace`,
  `delete_forward`, `delete_selection`; broader operations through
  `Command::execute`.
- Modes: `Mode::{Normal, Insert, Visual(VisualMode)}`, `Editor::set_mode`,
  `Command::EnterMode`.
- Movement: `Editor::move_cursor(Motion, count, extend)` using grapheme,
  word, paragraph, bracket, and line primitives.
- Selection: `Editor::select`, `select_with_mode`, `select_all`,
  `Editor::selection() -> SelectionInfo`.
- History: `undo`, `redo`, `break_undo_group`. All operations return
  `CommandResult { changed, version, mode }`.
- File errors return `EditorError` through `Result`.

## Boundaries

- Public API is Manja-owned. Floem types stay in private fields/adapters.
  `Rope` is the single deliberate re-export for syntax zero-copy sharing.
- No plugin host, keymap, LSP, syntax, picker, or GPUI code lives here.
  `Command`/`execute` is the keymap and plugin dispatch seam.
- File I/O is synchronous and local to this crate; call it from a worker or
  accept the blocking call in the host.
- Source license: GPL-3.0-or-later. Dependency licenses: MIT
  (`floem-editor-core`) and Apache-2.0 (`floem_rope`).

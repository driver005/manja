# manja-editor upstream

`crates/manja-editor` is first-party Manja source licensed
GPL-3.0-or-later. It wraps `floem-editor-core` as an external dependency; no
Floem source is vendored in this crate.

## Floem dependencies

| Crate | Source | Exact version | License |
|---|---|---|---|
| `floem-editor-core` | crates.io, `https://github.com/lapce/floem` | `=0.3.0` | MIT |
| `floem_rope` | crates.io, transitive dependency of `floem-editor-core` | `0.3.0` (locked) | Apache-2.0 |

`floem-editor-core` 0.3.0 is declared with
`default-features = false`; the optional `style` and `serde` features are not
enabled. No Floem UI, renderer, style, or application crate is a dependency, and
this crate has no GPUI dependency.

`floem_rope` 0.3.0 is Apache-2.0, derived from xi-editor's rope and modified by
the Floem contributors. It is used through `floem-editor-core`'s
`floem_editor_core::rope` re-export; the exact same `Rope` type is re-exported
from `manja_editor::Rope` for syntax consumers.

## What `floem-editor-core` 0.3.0 provides

Source inspected in the published `0.3.0` crate:

- `buffer/mod.rs` and `buffer/rope_text.rs`: `Buffer`, an authoritative
  persistent `Rope` with line-ending detection/normalization, transactional
  edit application, `InvalLines` invalidation ranges, undo/redo groups keyed by
  `EditType`, and a `RopeText` trait with line, UTF-8/grapheme, word, paragraph,
  and line-ending queries.
- `cursor.rs`: `Cursor`, `CursorMode` (`Normal`, `Visual`, `Insert`),
  cursor affinity, selection history, delta transforms, and yank data.
- `selection.rs`: `Selection` and `SelRegion` with ordered multi-region
  selections, merging, and delta transforms.
- `mode.rs`: `Mode`, `VisualMode` (`Normal`, `Linewise`, `Blockwise`), and
  `MotionMode`.
- `command.rs`: `EditCommand`, `MoveCommand`, and UI command enums. This crate
  uses the `EditCommand` subset that maps to text edits and mode switches;
  movement is executed by our adapter against `RopeText` primitives.
- `editor.rs`: `Action::do_edit` for modal-aware editing commands,
  `Action::insert` for character/text insertion (with optional auto-pair and
  auto-surround behavior, disabled here), `EditConf`, and `EditType`.
- `line_ending.rs`: LF/CRLF detection, normalization, and normalization deltas.
- `register.rs`: `Register` and the `Clipboard` trait.
- `indent.rs`, `word.rs`, `paragraph.rs`, `soft_tab.rs`, `char_buffer.rs`,
  `chars.rs`, `util.rs`: indentation helpers, word/word-cursor matching and
  navigation, paragraph boundaries, tab/indent helpers, and bracket matching.

It does not provide a GPUI view, soft-wrap/fold display map, file I/O, syntax
integration, or a public Manja-style API. It has no keymap/modal input layer,
so this crate owns mode/selection movement commands on top of its primitives.

## Ownership boundaries

- Floem `Buffer`, `Cursor`, `Selection`, `Register`, `EditCommand`, `EditConf`,
  `Action`, `InvalLines`, and rope deltas are private implementation details of
  `Editor`. They do not appear in public function signatures.
- Public types (`DocumentId`, `Mode`, `VisualMode`, `Motion`, `Command`,
  `CommandResult`, `TextRange`, `TextPosition`, `SelectionInfo`, `Viewport`,
  `DisplayLine`, `LineEnding`, `TextSnapshot`, `EditorError`) are Manja-owned.
- `Rope` is intentionally re-exported because syntax must use the same
  persistent rope type without copying the document. `TextSnapshot` carries a
  cheap reference-counted rope clone plus the monotonic version.
- File I/O is synchronous `std::fs` inside this crate behind `Editor::open_file`,
  `Editor::save`, and `Editor::save_to`; callers can run those off the UI thread.
- This crate does not implement plugins, keymaps, LSP, syntax highlighting,
  pickers, or rendering. `Command` / `Editor::execute` and `TextSnapshot` are the
  seams for those layers.

## Behavior notes and limitations

- Initial mode is `Normal`; initial version is `0`.
- `Buffer::new` normalizes lone `CR` characters to the detected line ending
  (Floem core behavior). LF and CRLF line endings are preserved.
- Undo grouping follows Floem's `EditType` rules. Consecutive inserts or
  deletes share a group; movement, selection changes, mode changes, and other
  edit types break groups. `Editor::break_undo_group` exposes an explicit seam.
- There is no soft wrap or folding: a display line is one logical line.
- Movement is implemented in this crate using core `RopeText`/`WordCursor`
  primitives because the core exposes movement helpers but no command runner.
- Multi-cursor core support exists but is not part of the public Manja API yet;
  selection-changing operations collapse to a single region/caret.
- Clipboard commands are not exposed yet; the core `Clipboard` seam is inert.

# Manja architecture

## Scope

Current implementation window:

1. Official GPUI application shell.
2. Independent editing layer over `floem-editor-core`.
3. Tree-sitter syntax and a project-owned language registry.
4. Single-document GPUI editor view with file open/save, virtualized rendering,
   modal input, undo, scrolling, and visible-range tree-sitter syntax coloring.
   Find and background syntax workers are pending.

Out of scope: plugin host and LazyVim layer (owned separately later), LSP,
completion, terminal, pickers, sessions, collaboration, and multi-buffer views.

## Crates and dependency direction

```text
manja-app (GPUI window/input/rendering)
  ├── manja-editor      UI-independent editing layer
  │     └── floem-editor-core -> floem_rope
  ├── manja-syntax      UI-independent syntax service
  │     ├── tree-sitter, tree-sitter-highlight
  │     └── manja-languages (language metadata/queries)
  └── manja-languages
```

Rules:

- `manja-editor`, `manja-syntax`, and `manja-languages` do not depend on GPUI or
  on Floem UI/renderer crates.
- GPUI types do not enter the editor or syntax APIs. `manja-editor` exposes
  Manja-owned document, command, selection, and viewport types.
- Floem editor types remain inside `manja-editor`.
- `manja-app` owns the window, key and mouse handling, the custom editor
  element, text shaping/rendering, and conversion from input to editor commands.
- Syntax highlighting returns semantic spans. Theme colors stay in the app.

## Text and version flow

```text
user input
  -> manja-editor command
  -> floem-editor-core/rope update, version++
  -> manja-syntax incremental parse request for new version
  -> SyntaxSnapshot(version): highlight spans for visible range
  -> manja-app paints only visible display rows
```

The editor core owns the authoritative rope. Syntax must consume snapshots/slices
from that rope and must not maintain a second document copy. Parse results carry
the version they were built from; stale results are discarded.

## Threading

- UI thread: GPUI window, input, rendering, and synchronous editor commands.
- Syntax parsing/highlighting is designed to run on background workers against
  immutable text snapshots, with version checks. The current app wires the
  synchronous visible-range path on the UI thread first; moving parse/highlight
  work to a worker is a follow-up.
- The current `SyntaxHighlighter` reparses when the document version changes
  because `manja-editor` does not yet expose edit deltas. The `manja-syntax`
  incremental `apply_byte_edit` API is ready for that next step.
- File I/O must not block the UI thread once the editor view is integrated.
  Current file open/save in `manja-app` still calls the synchronous
  `manja-editor` file API on the UI thread; moving it to a worker is a
  follow-up.

## App integration notes

- `Shell` owns one `Editor`, the viewport/scroll state, focus, and the
  `HighlightProvider`. `editor_view` renders one custom GPUI canvas and paints
  only `Editor::visible_lines` plus a small overscan; there is no retained
  element per document line.
- `SyntaxHighlighter` implements `HighlightProvider`: it owns a `SyntaxSession`,
  detects the language from the editor path, highlights the visible byte range,
  and maps tree-sitter capture names to semantic line-local `TokenSpan`s.
  Theme colors stay in `editor_view`; no syntax colors or syntax types leak into
  `manja-editor` or `manja-syntax`.
- Keyboard Escape is handled by the editor (insert/visual to normal). Quit is
  Ctrl/Cmd+Q, window close, or the explicit Quit action used by smoke mode.

## Style and tests

Rust 1.100, edition 2024, one `rustfmt.toml` for all crates. Required gates:
`cargo fmt --all --check`, workspace clippy with warnings denied, workspace
tests, and GPUI smoke runs under Xvfb.

# Manja

A native Rust editor built with official GPUI, the independent Floem editor
core, and tree-sitter.

![Manja editor showing a syntax-highlighted Rust file in insert mode](docs/editor-screenshot.png)

The previous C++ prototype is preserved on the `cpp-prototype` Git tag. This
workspace replaces it with a smaller set of independent crates and without
vendored editor source.

## Stack

- **UI and text rendering:** official `gpui` + `gpui_platform` (Apache-2.0).
- **Editor model:** `floem-editor-core` + `floem_rope` (MIT / Apache-2.0),
  wrapped by the project-owned `manja-editor` crate. No Floem UI is linked.
- **Syntax:** official `tree-sitter` + `tree-sitter-highlight` (MIT).
- **Languages:** project-owned metadata and permissively licensed query
  assets.

```text
manja-app (GPUI)
  ├── manja-editor    -> floem-editor-core -> floem_rope
  ├── manja-syntax    -> tree-sitter, tree-sitter-highlight
  └── manja-languages
```

## Workspace

```text
crates/
  manja-app/        GPUI binary, window, editor view
  manja-editor/     Manja-owned editor API over Floem's editor core
  manja-syntax/     Incremental parsing and highlighting
  manja-languages/  Language definitions and query assets
```

## Development

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p manja-app
MANJA_SMOKE_FRAMES=3 xvfb-run -a cargo run -p manja-app -- path/to/file
```

The workspace uses Rust 1.100, edition 2024, and one `rustfmt.toml` for every
first-party crate. See `docs/architecture.md` for boundaries and
`UPSTREAM.md` for dependency pins.

## Current scope

- GPUI window shell and smoke mode (`MANJA_SMOKE_FRAMES`,
  `MANJA_SMOKE_TRIGGER`; the Escape smoke trigger dispatches the explicit Quit
  action, while a keyboard Escape changes editor mode).
- Independent editor layer over Floem's editor core.
- Tree-sitter incremental syntax and built-in language registry.
- Single-document GPUI editor view over `manja-editor`: the first CLI argument
  opens a file and errors to stderr on failure, otherwise the app starts
  untitled; Ctrl/Cmd+S saves; header, window title, and status bar show path,
  mode, Ln/Col, version, and clean/modified state.
- The editor surface is one custom GPUI canvas that shapes and paints only the
  visible logical lines plus overscan (gutter, monospace text, caret, selection,
  and current-line highlight). Cursor movement, wheel/PageUp/PageDown, and window
  resize adjust the viewport.
- Input covers insert-mode typing (Unicode, paste via Ctrl/Cmd+V, Enter, Tab,
  Backspace, Delete), Escape to normal mode, and normal/visual basics
  (`h/j/k/l`, `i/a/x`, arrows, `v`/`V`, Ctrl/Cmd+Z, Ctrl/Cmd+Shift+Z/Ctrl+Y).
  A configurable table in `crates/manja-app/src/keymap.rs` maps keys to
  `manja-editor::Command` where possible.
- Tree-sitter syntax coloring is wired through `SyntaxHighlighter`: visible
  lines are highlighted from the editor rope snapshot, with capture names mapped
  to semantic token classes and app-owned theme colors. Edits currently reopen
  the syntax session and reparse; incremental edit deltas are the next
  performance step.

Not yet implemented in the app: Ctrl/Cmd+Shift+S (save-as), file picker/open
command, mouse click-to-place-cursor, touches/operators/multi-key sequences,
async file I/O, find, and background syntax workers.

Out of scope for now: plugin host, LazyVim-style modal layer, LSP, completion,
terminal, pickers, sessions, collaboration, and multi-buffer views.

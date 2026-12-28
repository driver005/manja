# Manja

A native Rust editor built with official GPUI, the independent Floem editor
core, and tree-sitter.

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
```

The workspace uses Rust 1.100, edition 2024, and one `rustfmt.toml` for every
first-party crate. See `docs/architecture.md` for boundaries and
`UPSTREAM.md` for dependency pins.

## Current scope

- GPUI window shell and smoke mode.
- Independent editor layer over Floem's editor core.
- Tree-sitter incremental syntax and built-in language registry.
- Next: GPUI editor view, file open/save, highlighting, scrolling, undo, find.

Out of scope for now: plugin host, LazyVim-style modal layer, LSP, completion,
terminal, pickers, sessions, collaboration, and multi-buffer views.

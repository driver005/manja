# Manja architecture

This workspace replaces the previous C++ prototype. The retained C++ work is on
the `cpp-prototype` tag as a design reference only.

## Scope

The current implementation covers:

1. Rust workspace and GPUI application shell.
2. Zed-derived text and syntax foundations.
3. Incremental tree-sitter parsing, highlights, injections, folds, brackets,
   indentation, and outline queries.
4. A single-document editor kernel and GPUI editor view.

Out of scope for this pass: plugin host, LazyVim-style modal editing, LSP, AI,
completion, terminal, file pickers, sessions, collaboration, and multi-buffer
projections.

## Dependency direction

```text
manja-app
  -> manja-editor
       -> manja-text
  -> manja-syntax
       -> manja-languages
       -> manja-text (versioned text snapshots for parse requests)
  -> manja-languages
```

Dependencies point downward. `manja-syntax`, `manja-text`, and
`manja-editor` must not depend on GPUI or on `manja-app`. `manja-app` owns GPUI
windows, input, and rendering.

## Data flow

```text
edit transaction
  -> manja-text snapshot at version N
  -> manja-editor updates selection/undo/display map
  -> manja-syntax schedules incremental parse at version N
  -> SyntaxSnapshot(N): highlight spans, folds, brackets, indents, outline
  -> manja-app renders only the visible display rows
```

- `manja-text` is the only owner of document bytes. Snapshots are immutable and
  cheap to clone.
- `manja-syntax` never stores an authoritative document copy. It retains parse
  trees and query results keyed to text versions.
- `manja-editor` owns editing state and display projection, not syntax parsing.
- `manja-app` owns windows and views. It never mutates a buffer outside an
  editor transaction.

## Synchronization

- Edits advance a monotonic version.
- Syntax work carries the version it started from. A result for an old version
  is discarded.
- Syntax parsing and query evaluation may run on worker threads. `SyntaxSnapshot`
  values are immutable and safe to hand to the UI thread.
- The GPUI/UI thread owns windows, views, input focus, and synchronous editor
  mutations. Long parses or file I/O must not block it.

## Style

- Rust edition 2024, pinned toolchain, `rustfmt.toml` inherited from Zed.
- All workspace crates use the same formatting, lint, and test commands.
- Public items carry rustdoc. Architecture decisions live in `docs/`.
- Vendor-derived source keeps a per-crate `UPSTREAM.md` and GPL notice, and is
  formatted with the same rustfmt settings.

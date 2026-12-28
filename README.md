# Manja

A native Rust editor built on Zed's GPL syntax stack and official GPUI.

The previous C++ prototype is preserved on the `cpp-prototype` Git tag. This
branch starts a new Rust workspace and keeps only the useful design decisions:
GPL-3.0-or-later for the application, official Apache-2.0 GPUI crates, Zed's
syntax and text infrastructure adapted behind project interfaces, and an
application/plugin boundary owned by this project.

## Workspace

```text
crates/
  manja-app/        GPUI binary and window lifecycle
  manja-text/       adapted Zed rope/text foundations
  manja-editor/     document, edit, undo, selection, and display model
  manja-syntax/     adapted Zed syntax layer and tree-sitter sessions
  manja-languages/  built-in language definitions and query assets
```

Planned but intentionally out of the current implementation window:

- plugin API and host
- LazyVim-style modal layer
- LSP, completion, terminal, pickers, sessions
- multi-buffer projections

## Development

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p manja-app
```

The workspace uses Rust 2024 and the pinned toolchain in `rust-toolchain.toml`.
Zed's `rustfmt.toml` settings are the single project style.

## Source and licenses

- Application source: GPL-3.0-or-later.
- Adapted Zed source: GPL-3.0-or-later, with provenance under each crate's
  `UPSTREAM.md`.
- GPUI dependencies: Apache-2.0.
- Query assets and vendored data retain their upstream notices.

See `UPSTREAM.md` and `docs/zed-crate-inventory.md`.

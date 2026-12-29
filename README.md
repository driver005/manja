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
  wrapped by the project-owned `editor` crate. No Floem UI is linked.
- **Syntax:** official `tree-sitter` + `tree-sitter-highlight` (MIT).
- **Plugins:** `syntax` plus one C-ABI language plugin crate per bundled
  language, each with its own grammar pin, query assets, and manifest.
- **Plugin ABI:** one hand-written schema (`abi/plugin.v1.toml`) rendered by the
  generator-only `wrapper` crate into `include/manja/plugin.h` and the generated
  `abi` contract crate. `abi` carries the generated service vtables, request and
  reply enums, `compute` dispatch, and glue, plus the generic `ManjaSession`
  handle alias.

```text
abi/plugin.v1.toml -> wrapper (generator) -> include/manja/plugin.h + crates/abi

app (GPUI)
  ├── editor    -> floem-editor-core -> floem_rope
  ├── runtime   -> C-ABI dynamic plugin host + generic PluginService<S> registry
  └── abi       -> generated ABI types, service calls/replies, vtables, glue

plugins/ (self-contained cdylib plugin crates + manifests)
  ├── syntax/         generic syntax plugin crate + plugin.toml
  └── langs/<language>/  language plugin crate + plugin.toml
```

`app` has no direct dependency on `syntax`, language plugin crates, or the
`wrapper` generator. It depends on `abi` for generated service requests,
replies, vtables, and glue, and on `runtime` for the generic service handle and
plugin lifecycle. It loads plugins at startup with `--plugins <dir>`; every
syntax/language plugin is a `cdylib` behind the versioned C ABI. Runtime's
service registry is generic over schema-generated service interfaces:
`PluginService<S>::compute(call)` dispatches a generated request and returns the
generated reply. App-owned wrappers turn the generated syntax calls into safe
sessions, highlight batches, and line-local spans; `DocumentPlugin` is an
in-process host plugin serving the app's document snapshots through the same
generic service flow.

## Workspace

```text
abi/        Hand-written ABI schema (`plugin.v1.toml`)
crates/
  app/        GPUI binary, window, editor view, document plugin, highlight host
  abi/        Generated Rust ABI contract crate (types, constants, glue)
  runtime/    Dynamic C-ABI plugin host and generic service/runtime API
  editor/     Manja-owned editor API over Floem's editor core
  wrapper/    ABI generator tool (`cargo run -p wrapper -- generate|check`)
plugins/
  syntax/              Generic incremental parsing/highlighting plugin crate + manifest
  langs/<language>/    One self-contained language plugin crate + manifest per language
```

## Development

```sh
cargo run -p wrapper -- generate
cargo run -p wrapper -- check
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace
cargo run -p app -- --plugins plugins
MANJA_SMOKE_FRAMES=3 xvfb-run -a cargo run -p app -- --plugins plugins path/to/file
```

Edit `abi/plugin.v1.toml`, not generated files. `include/manja/plugin.h` and
`crates/abi/src/*.rs` are rendered by `wrapper` with `// @generated` headers.

The workspace uses Rust 1.100, edition 2024, and one `rustfmt.toml` for every
first-party crate. See `docs/architecture.md` for boundaries and
`UPSTREAM.md` for dependency pins.

## Current scope

- GPUI window shell and smoke mode (`MANJA_SMOKE_FRAMES`,
  `MANJA_SMOKE_TRIGGER`; the Escape smoke trigger dispatches the explicit Quit
  action, while a keyboard Escape changes editor mode).
- Independent editor layer over Floem's editor core.
- Tree-sitter incremental syntax and dynamic per-language plugins loaded from
  the user-supplied `--plugins <dir>` directory at startup.
- Single-document GPUI editor view over `editor`: `--plugins <dir>` supplies
  the plugin directory, the optional positional file argument opens a file and
  errors to stderr on failure, otherwise the app starts untitled; Ctrl/Cmd+S
  saves; header, window title, and status bar show path, mode, Ln/Col, version,
  and clean/modified state.
- The editor surface is one custom GPUI canvas that shapes and paints only the
  visible logical lines plus overscan (gutter, monospace text, caret, selection,
  and current-line highlight). Cursor movement, wheel/PageUp/PageDown, and window
  resize adjust the viewport.
- Input covers insert-mode typing (Unicode, paste via Ctrl/Cmd+V, Enter, Tab,
  Backspace, Delete), Escape to normal mode, and normal/visual basics
  (`h/j/k/l`, `i/a/x`, arrows, `v`/`V`, Ctrl/Cmd+Z, Ctrl/Cmd+Shift+Z/Ctrl+Y).
  A configurable table in `crates/app/src/keymap.rs` maps keys to
  `editor::Command` where possible.
- Syntax coloring is wired through `SyntaxHighlighter` and the C-ABI plugin
  runtime: the app registers its editor snapshot provider as the host
  `document.app` document plugin, loads manifests and `cdylib`s from
  `--plugins <dir>`, activates the services, and serves bounded immutable
  editor rope snapshots through host callbacks. Language plugins register
  generated `abi::LanguageService` vtables; the app's `LanguageResolver` queries
  active language services through `runtime::PluginService<S>::compute`, matches
  the editor path (exact filename first, then case-insensitive extension), and
  passes a `ManjaLanguageCatalogV1` to syntax session creation. The app obtains
  a generic `runtime::PluginService<abi::SyntaxService>` and owns the syntax
  session, highlight collector, and highlight batch wrappers over generated
  `abi::SyntaxCall`/`abi::SyntaxReply` values; sessions use the generic
  `abi::ManjaSession` handle. Visible lines are highlighted from the app-owned
  batch, with capture names mapped to semantic token classes and app-owned theme
  colors. Single safe edit deltas use incremental session updates; other
  revisions reopen the session and reparse. The document plugin is an ordinary
  in-process host plugin over the same generic registry and generated
  `abi::DocumentCall`/`abi::DocumentReply` service.

Not yet implemented in the app: Ctrl/Cmd+Shift+S (save-as), file picker/open
command, mouse click-to-place-cursor, touches/operators/multi-key sequences,
async file I/O, find, and background syntax workers.

Out of scope for now: LazyVim-style modal layer, LSP, completion, terminal,
pickers, sessions, collaboration, and multi-buffer views.

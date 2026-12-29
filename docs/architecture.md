# Manja architecture

## Scope

Current implementation window:

1. Official GPUI application shell.
2. Independent editing layer over `floem-editor-core`.
3. C-ABI plugin runtime dynamically loading the tree-sitter syntax service and
   per-language plugin cdylibs from a user-supplied plugin directory.
4. Single-document GPUI editor view with file open/save, virtualized rendering,
   modal input, undo, scrolling, and visible-range syntax coloring through the
   runtime. Find and background syntax workers are pending.

Out of scope: LazyVim layer, LSP, completion, terminal, pickers, sessions,
collaboration, and multi-buffer views.

## Crates and dependency direction

```text
abi/plugin.v1.toml  single hand-written ABI schema
  └── wrapper       generator tool (not linked into runtime or plugins)
        ├── include/manja/plugin.h
        └── crates/abi (generated Rust ABI types, constants, glue)

app (GPUI window/input/rendering, document provider, highlight host)
  ├── editor      UI-independent editing layer
  │     └── floem-editor-core -> floem_rope
  └── runtime     dynamic C-ABI plugin host, safe syntax/language/document API
        └── abi

plugins/syntax + plugins/langs/<language>   dynamically loaded cdylib plugins (not linked into app)
  └── abi
plugins/**/plugin.toml                 runtime manifests discovered recursively from `--plugins <dir>`
```

`app` depends only on `editor` and `runtime` plus GPUI; it has no direct
dependency on `syntax`, language plugin crates, `abi`, or the `wrapper`
generator. No raw FFI types are stored in `app`.

Rules:

- `editor`, `runtime`, `syntax`, and language plugin crates do not depend on
  GPUI or on Floem UI/renderer crates.
- GPUI types do not enter the editor, runtime, or plugin APIs. `editor` exposes
  Manja-owned document, command, selection, and viewport types.
- Floem editor types remain inside `editor`.
- `app` owns the window, key and mouse handling, the custom editor element,
  text shaping/rendering, and conversion from input to editor commands.
- `plugins/syntax` and every `plugins/langs/<language>` crate are plugins behind
  the versioned C ABI in `include/manja/plugin.h`; `runtime` owns the host
  callbacks, loaded library handles, and copied descriptor data. `abi/plugin.v1.toml` is the single
  source of truth; run `cargo run -p wrapper -- generate` after schema changes
  and `cargo run -p wrapper -- check` in gates.
- Syntax highlighting returns semantic spans. Theme colors stay in the app.

## Text and version flow

```text
user input
  -> editor command
  -> floem-editor-core/rope update, version++
  -> app publishes immutable rope snapshot (doc id, version) in
     AppDocumentProvider (bounded per-document eviction)
  -> runtime SyntaxSession::highlight(version, visible range)
     <- plugin reads document bytes through host callbacks routed to the
        app-hosted document.app document service plugin
  -> runtime HighlightBatch names/spans
  -> app maps names to TokenClass and line-local TokenSpans
  -> app paints only visible display rows
```

The editor core owns the authoritative rope. `AppDocumentProvider` retains only
bounded persistent `editor::Rope` clones keyed by `(document, version)`; it
never stores full text strings and never writes to the editor. Parse results
carry the version they were built from; stale results are discarded.

## Threading

- UI thread: GPUI window, input, rendering, and synchronous editor commands.
- Syntax parsing/highlighting is designed to run on background workers against
  immutable text snapshots, with version checks. The current app wires the
  synchronous visible-range path on the UI thread first; moving parse/highlight
  work to a worker is a follow-up.
- `AppDocumentProvider` is `Send + Sync` and supports arbitrary valid byte-range
  reads (including mid-UTF-8 offsets) from worker threads. It is exposed through
  the host `document.app` plugin as a generated document service; the runtime
  clones the active service handle under a short lock and never holds registry
  locks during callback calls.
- File I/O must not block the UI thread once the editor view is integrated.
  Current file open/save in `app` still calls the synchronous
  `editor` file API on the UI thread; moving it to a worker is a
  follow-up.

## App integration notes

- `Shell` owns one `Editor`, the viewport/scroll state, focus, and one
  `SyntaxHighlighter` for the window lifetime. New/open documents reset the
  highlighter's document state instead of replacing the runtime host, so the
  process-global syntax plugin has a single active runtime. Dropping the shell
  drops the highlighter, which shuts the runtime down cleanly.
- `SyntaxHighlighter` owns `PluginRuntime` and `Arc<AppDocumentProvider>`,
  registers the app `DocumentPlugin` through `register_host_plugin`, activates
  the document service, loads manifests from the user-supplied `--plugins <dir>`
  directory with `PluginRuntime::load_plugins_dir`, activates remaining plugins,
  and obtains a safe `runtime::SyntaxService`. Loading, activation,
  missing-service, and plugin-call failures degrade to plain text without
  crashing; the last error is surfaced in the status bar when startup fails.
- On `prepare`, the highlighter publishes the current editor snapshot, detects
  the language with `PluginRuntime::find_language_by_path`, and creates or
  reopens a `runtime::SyntaxSession` on document, language, or version changes.
  A single safe edit delta from `Editor::edits_since` is applied through
  `SyntaxSession::apply_edit` only when the old snapshot is still retained;
  multiple deltas, multi-version jumps, missing history, or a plugin error fall
  back to reopening the session at the current version. This favors correctness
  over incremental reuse.
- `SyntaxHighlighter` maps `HighlightBatch` capture names to app semantic
  `TokenClass` values and produces the same non-overlapping, line-local
  `TokenSpan`s as before. Theme colors stay in `editorview`; no syntax,
  runtime FFI, or tree-sitter types leak into `editor` or the GPUI view.
- Keyboard Escape is handled by the editor (insert/visual to normal). Quit is
  Ctrl/Cmd+Q, window close, or the explicit Quit action used by smoke mode.

## Style and tests

Rust 1.100, edition 2024, one `rustfmt.toml` for all crates. Required gates:
`cargo fmt --all --check`, workspace clippy with warnings denied, workspace
tests, and GPUI smoke runs under Xvfb.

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
        └── crates/abi (generated Rust ABI types, constants, glue, service handle)

app (GPUI window/input/rendering, document plugin, language resolver, highlight host)
  ├── editor      UI-independent editing layer
  │     └── floem-editor-core -> floem_rope
  ├── runtime     dynamic C-ABI plugin host and generic PluginService<S> registry
  │     └── abi
  └── abi         generated service calls/replies, vtables, glue, and ManjaSession

plugins/syntax/ + plugins/langs/<language>/   dynamically loaded cdylib plugins (not linked into app)
  └── abi
plugins/**/plugin.toml                 runtime manifests discovered recursively from `--plugins <dir>`
```

`app` depends on `editor`, `runtime`, and `abi` plus GPUI; it has no direct
dependency on `syntax`, language plugin crates, or the `wrapper` generator.
`app` uses generated `abi` request/reply/vtable/glue types through the generic
runtime service handle; plugin-specific safe wrappers (language resolution,
syntax sessions, highlight collector/batch, edit and span values) live in `app`,
not `runtime`. Tree-sitter and plugin implementation types never enter `app`.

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
  callbacks, loaded library handles, and generic service registry. `runtime` is
  language-agnostic: it has no language registry, language metadata type, or
  language lookup API. Language plugins register generated language-service
  vtables through `host->register_language_service`. `abi/plugin.v1.toml` is the
  single source of truth; run `cargo run -p wrapper -- generate` after schema
  changes and `cargo run -p wrapper -- check` in gates.
- Syntax highlighting returns semantic spans. Theme colors stay in the app.

## Text and version flow

```text
user input
  -> editor command
  -> floem-editor-core/rope update, version++
  -> app publishes immutable rope snapshot (doc id, version) in
     AppDocumentProvider (bounded per-document eviction)
  -> app language resolver queries active LanguageService plugins through
     runtime::PluginService<abi::LanguageService>::compute(Descriptor)
     and matches exact filename first, then extension case-insensitively
  -> app builds abi::ManjaLanguageCatalogV1 (primary descriptor + all active
     descriptors for injections) and sends abi::SyntaxCall::CreateSession
     through runtime::PluginService<abi::SyntaxService>::compute
  -> app-owned syntax session sends abi::SyntaxCall::Highlight
     <- plugin reads document bytes through host callbacks routed to the
        app-hosted document.app document plugin (generated DocumentCall/Reply)
  -> app-owned HighlightCollector accumulates the plugin highlight sink into
     an app-owned HighlightBatch
  -> app maps names to TokenClass and line-local TokenSpans
  -> app paints only visible display rows
```

`runtime::PluginRuntime` exposes `service::<S>()`, `services::<S>()`, and
`require_service::<S>()` for any schema-generated service interface `S`; the
returned `runtime::PluginService<S>` alias wraps generated `abi::PluginService`
and exposes only `plugin_id`, `is_available`, and
`compute(&self, call: S::Call) -> Result<S::Reply, RuntimeError>`. Runtime calls
the generated `abi::ServiceVtable::compute` dispatch and contains no
syntax-specific, document-specific, or language-specific client methods. All
session handles use the generic `abi::ManjaSession` alias, including the syntax
service session handle. The generated `abi::SyntaxCall`/`SyntaxReply`,
`abi::DocumentCall`/`DocumentReply`, and
`abi::LanguageCall`/`LanguageReply` enums come from the schema through
`wrapper`.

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
  and obtains a generic `runtime::PluginService<abi::SyntaxService>` through
  `service::<abi::SyntaxService>()`. Loading, activation, missing-service, and
  plugin-call failures degrade to plain text without crashing; the last error is
  surfaced in the status bar when startup fails.
- The app-owned `LanguageResolver` in `crates/app/src/language.rs` queries
  active `abi::LanguageService` handles in registration order, validates
  borrowed descriptors through `abi::ManjaLanguageDescriptorV1::to_rust`, skips
  invalid descriptors, matches exact filenames before case-insensitive
  extensions, and keeps the matched descriptor pointer plus all valid active
  descriptor pointers for the syntax catalog. Runtime performs no language
  matching or descriptor validation.
- The app-owned syntax wrappers in `crates/app/src/syntax/` build syntax
  `ManjaSession` handles, incremental `SyntaxEdit` values, the highlight sink
  collector, and app-owned `HighlightBatch`/`HighlightSpan` results on top of
  `PluginService::compute` and generated `abi::SyntaxCall`/`abi::SyntaxReply`
  variants for create, apply-edit, highlight, and destroy. Session creation
  carries `abi::ManjaLanguageCatalogV1` with the resolved primary language and
  the injection lookup catalog. The syntax plugin resolves injected languages
  from that catalog rather than calling host lookup callbacks. The document
  plugin implements the generated `abi::DocumentServiceHandler` and registers
  its vtable through the generic host-plugin lifecycle; host callbacks route
  document reads to it through `DocumentCall`/`DocumentReply`.
- On `prepare`, the highlighter publishes the current editor snapshot, resolves
  the path through the app language resolver, and creates or reopens an
  app-owned `SyntaxSession` on document, language, or version changes. A single
  safe edit delta from `Editor::edits_since` is applied through the app wrapper
  only when the old snapshot is still retained; multiple deltas, multi-version
  jumps, missing history, or a plugin error fall back to reopening the session
  at the current version. This favors correctness over incremental reuse.
- `SyntaxHighlighter` maps app-owned highlight batch capture names to app
  semantic `TokenClass` values and produces non-overlapping, line-local
  `TokenSpan`s. Theme colors stay in `editorview`; no runtime FFI or tree-sitter
  types leak into `editor` or the GPUI view.
- Keyboard Escape is handled by the editor (insert/visual to normal). Quit is
  Ctrl/Cmd+Q, window close, or the explicit Quit action used by smoke mode.

## Style and tests

Rust 1.100, edition 2024, one `rustfmt.toml` for all crates. Required gates:
`cargo fmt --all --check`, workspace clippy with warnings denied, workspace
tests, and GPUI smoke runs under Xvfb.

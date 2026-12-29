# syntax

Incremental tree-sitter parsing and semantic highlighting for Manja.

The crate builds as an `rlib` and a C ABI `cdylib` plugin with plugin ID
`syntax.tree-sitter`. It implements the `ManjaSyntaxServiceV1` contract from
`include/manja/plugin.h` and exports the entry symbol
`manja_plugin_descriptor_v1`. Session handles use the generic `ManjaSession`
alias; the host reaches the service only through the generated
`abi::SyntaxCall`/`abi::SyntaxReply` dispatch and
`runtime::PluginService<abi::SyntaxService>::compute`. Language plugins publish
their descriptors through the generic language service; the app resolves them
into the language catalog passed to syntax session creation.

## Host contract

- **Language data** comes only from the app-supplied
  `ManjaLanguageCatalogV1`: the catalog's `primary` descriptor starts the
  session, and its `languages` list supplies descriptors for injected language
  lookup. The plugin reads the descriptor ID, `get_grammar`, and the highlight,
  injection, locals, and tags query strings. There is no static language
  registry, no dependency on `languages`, and no host lookup callback.
- The descriptor `grammar_abi_version` is validated against the plugin contract
  (15). The actual `TSLanguage` returned by `get_grammar` is validated against
  tree-sitter's compatible ABI range (currently 13..=15), so grammars such as
  JSON that report ABI 14 are accepted.
- **Document text** is never copied into a second authoritative document. The
  plugin reads bytes through `host->document_length` and `host->document_read`
  in chunks. Tree-sitter's streaming parser callback and query node-text
  provider pull ranges on demand.

## Service behavior

- `create_session(host, catalog, document, version)` validates the catalog,
  loads the primary descriptor's grammar, compiles its queries, and parses the
  document version through the host-backed `TextSnapshot`. Null catalogs and
  null list pointers with a nonzero count are rejected; a null primary
  descriptor is reported as `MANJA_ERR_NOT_FOUND`.
- `apply_edit(session, document, delta)` validates monotonically increasing
  versions and edit bounds. When both the old session version and the delta's
  new version are readable through the host, it derives a tree-sitter
  `InputEdit` (old/new byte offsets and row/column points) and applies an
  incremental reparse. If either version is not readable, it marks the session
  dirty with the target version and expected length and reparses from host text
  on the next `highlight` call.
- `highlight(session, document, version, range, sink)` ensures the tree matches
  the requested version, queries only the requested visible byte range using
  the host descriptor's queries (following injections through descriptors
  listed in the session catalog), and emits one coarse batch through
  `sink->emit`. Span
  `highlight_id` values index the emitted UTF-8 capture `names`; no colors are
  produced. Older versions are rejected as stale; a newer readable version is
  reparsed from host text.
- `destroy_session(session)` removes the session; the session table is
  thread-safe and calls may come from any thread. Every C ABI entry point
  catches panics and returns an error status.

## Activation

`activate(host)` validates the host API layout/ABI, stores the copied host API
table, and registers the `ManjaSyntaxServiceV1` vtable through
`host->register_syntax_service`. `deactivate()` clears all sessions and service
state. The plugin instance pointer remains a static address, so stale vtable
calls after deactivation fail with `MANJA_ERR_INVALID_STATE` rather than
dereferencing freed memory.

## Pure-Rust APIs

`SyntaxService`, `SyntaxSession`, `SyntaxSnapshot`, `HighlightSet`,
`TextSnapshot`, `ByteEdit`, and `TextEdit` remain public for tests and embedded
use (these pure-Rust session types are distinct from the C ABI `ManjaSession`
handle alias). They accept a host-compatible `ManjaLanguageDescriptorV1`
directly and do not require a plugin host. The pure API has no catalog
resolver, so injection queries are not followed there; the FFI service follows
injections through the descriptors listed in the session catalog.

## Limitations

- The query-walker highlight path follows captures from the host descriptor's
  highlight and injection queries. It does not apply `tree-sitter-highlight`'s
  locals-based highlight disambiguation; `HighlightConfiguration` is still
  built to validate the locals query.
- Fallback edits discard incremental reuse and reparse the full requested host
  version on the next highlight when the old or new version is unavailable.
- Highlight spans are clipped to the requested visible range and emitted as
  one coarse batch per call.
- The pure-Rust snapshot path only validates text length; callers must supply
  text for the same document version.

## Development

```sh
cargo fmt -p syntax -- --check
cargo clippy -p syntax --all-targets -- -D warnings
cargo test -p syntax
```

Tests use a mock `ManjaHostApiV1` with an in-memory document provider and Rust,
JSON (ABI 14), and Markdown fixture descriptors; they cover descriptor
metadata, activation/deactivation, highlighting, incremental edits and lazy
fallback, visible-range filtering, malformed source, injections, stale/unknown
languages, malformed descriptors, invalid arguments, wrong struct sizes, and
destruction.

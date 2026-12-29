# Plugin runtime

`runtime` is the dynamic C-ABI plugin host. It discovers `plugin.toml`
manifests, validates descriptors, loads dynamic libraries with `libloading`,
owns loaded libraries plus language and syntax-service registries, delegates
document access to a host provider, and exposes safe Rust types to the app.
There are no statically linked or built-in plugin descriptors.
`abi/plugin.v1.toml` is the single hand-written ABI schema; `wrapper` is a generator-only tool that renders
`include/manja/plugin.h` and the generated `abi` contract crate: types,
constants, descriptor helpers, and host/plugin glue.

## ABI expectations

All functions use the C calling convention. Every extensible struct starts with
`struct_size` and carries `abi_major` / `abi_minor`. ABI v1 is append-only within
major version 1. This runtime requires:

- plugin descriptor: exact v1 `struct_size`, `abi_major == 1`, `abi_minor <= 0`;
- language descriptor: exact v1 `struct_size`, same ABI major/minor;
- syntax service: exact v1 `struct_size`, same ABI major/minor, all four
  function pointers non-null;
- language `grammar_abi_version`: accepted range 13 through 15 (tree-sitter
  0.25). The declared constant in `plugin.h`/`abi` remains 15, but bundled
  grammars declaring 14 are accepted. The syntax layer performs the actual
  tree-sitter grammar compatibility check;
- `get_grammar`: function pointer must be non-null and must return a non-null
  borrowed `TSLanguage` pointer;
- strings are borrowed UTF-8 byte slices; arrays are borrowed for the call.
  The host copies every retained string, array entry, bracket pair, and query
  source into its own storage;
- `activate` is required; `deactivate` may be null;
- plugin IDs are non-empty `[A-Za-z0-9_.-]`; versions are `major.minor.patch`
  semver (optional `-pre` / `+build`).

C plugins include `manja/plugin.h` and export:

```c
const ManjaPluginDescriptorV1 *manja_plugin_descriptor_v1(void);
```

Rust plugins compile as `cdylib` and can use
`abi::export_plugin_descriptor!(descriptor_fn)` to emit the same symbol, with
`descriptor_fn` returning `&'static ManjaPluginDescriptorV1` or
`*const ManjaPluginDescriptorV1`. The Rust fixture defines the ABI layout
directly, proving the host does not rely on Rust ABI. Plugins must not
unwind/panic through the C boundary. Host callbacks catch internal panics and
return `MANJA_ERR_INTERNAL`, and return status codes rather than panicking on
invalid plugin input.

## Generated ABI and glue

`abi/plugin.v1.toml` describes constants, status codes, aliases, callback
typedefs, structs/fields, and host/plugin interfaces. Update generated outputs
with `cargo run -p wrapper -- generate`; `cargo run -p wrapper -- check` fails
if checked-in outputs differ. Generated files are marked `// @generated` and
carry no timestamps.

- `include/manja/plugin.h`: C ABI with typedefs for function-pointer fields.
- `crates/abi/src/types.rs`: `#[repr(C)]` structs, marker types, aliases, and
  callback function-pointer aliases.
- `crates/abi/src/consts.rs`: `PluginAbi`/`ManjaStatus` constants and
  `EMPTY_STRING`.
- `crates/abi/src/lib.rs`: crate re-exports, `ManjaString` helpers,
  descriptor `empty`/`new` constructors, and the descriptor export macro.
- `crates/abi/src/glue.rs`: `HostHandler` + `HostGlue<H>::build/with_handler`
  returning `ManjaHostApiV1`, and `SyntaxServiceHandler` +
  `SyntaxServiceGlue<H>::build/with_handler` returning
  `ManjaSyntaxServiceV1`. Trampolines cast the raw context to `H`, dispatch to
  the handler, and contain panics: i32 callbacks return
  `MANJA_ERR_INTERNAL`, void callbacks (`log`, `destroy_session`) swallow the
  panic. Builders are `unsafe`; the context must point to a live, aligned `H`
  for as long as any returned callback can run, and `H` must be `Sync` if
  callbacks overlap across threads.

The glue deliberately stops at callback dispatch; validation, registry,
manifest, and syntax parsing logic stay hand-written.

## Manifest format

`plugin.toml` has one `[plugin]` table:

```toml
[plugin]
id = "demo.language"
version = "1.2.3"
api_version = "1.0"
kind = "language"          # language | syntax | mixed | general
entry = "libdemo.so"       # relative to manifest directory or absolute
activation = "explicit"    # eager | lazy | explicit (default explicit)
dependencies = ["core"]    # optional, default []
extensions = ["demo"]      # optional plugin-specific tags
```

`api_version` accepts `major`, `major.minor`, or semver and must be compatible
with host API 1.0 (same major, minor no newer than host). `PluginManifest`
parses and validates without loading code; `PluginRuntime::discover_manifest`
does the same and rejects API mismatches before any library is loaded.
Manifest ID/version must match the descriptor exported by the library.

## Lifecycle

1. Load plugins with `load_manifest` for one `plugin.toml`, or
   `load_plugins_dir(dir)` to recursively discover plugin directories
   containing `plugin.toml` in deterministic sorted order (for example
   `plugins/syntax/plugin.toml` and `plugins/langs/<language>/plugin.toml`).
   Loading parses the manifest,
   checks API compatibility, loads the cdylib, validates the descriptor, checks
   duplicate plugin IDs, and registers the plugin inactive. It does not
   auto-activate.
2. Activate explicitly with `activate(id)`, or `activate_eager()` for plugins
   whose manifest says `eager`, or `activate_all()` in registration order.
   Dependencies activate first in declaration order; missing dependencies,
   cycles, and duplicate IDs return structured `RuntimeError` values. `lazy`
   and `explicit` plugins stay inactive until requested or needed by a
   dependent. `activation_order(id)` previews dependency order.
3. During `activate`, plugins may call `register_language` any number of times
   and may register one syntax service. Activation failure removes all
   contributions registered by that plugin.
4. `deactivate(id)` rejects deactivating a plugin with active dependents; on
   success it invokes the callback, removes that plugin's languages and syntax
   service, and clears active state.
5. `shutdown()` deactivates active plugins in reverse activation order, clears
   all registrations, and is idempotent. `Drop` calls `shutdown`.

No explicit plugin unload or hot reload API exists. Each `PluginRecord` owns a
`PluginLoader` holding the loaded `libloading::Library` plus validated plugin
descriptor metadata; all ABI descriptor validation/copying goes through that
one loader. Descriptor pointers, callbacks, and grammar pointers remain valid
while the runtime owns the record. Failed loads and validation drop the library
and leave no partial registration.

## Host callbacks and registries

`ManjaHostApiV1` callbacks are struct-associated `unsafe extern "C"` functions
stored in `HostContext`; no free functions implement host behavior.

- `log`: appends `LogEntry { level, plugin_id, message }`.
- `register_language`: validates and copies the descriptor, descriptor strings,
  arrays, brackets, queries, and grammar function pointer; rejects duplicate
  language IDs with `MANJA_ERR_ALREADY_EXISTS`. Returned `find_language`
  pointers stay valid while the runtime lives because language entries live in
  boxed allocations (removed entries are retired, not freed).
- `register_syntax_service`: validates/copies the vtable; only one service is
  allowed, a second registration returns `MANJA_ERR_ALREADY_EXISTS`.
- `find_language`: returns the host-owned descriptor pointer by language ID.
- `document_length` / `document_read`: delegate to the active
  `DocumentProvider`; provider errors map to ABI status codes
  (`NOT_FOUND`, `INVALID_ARGUMENT`, `UNSUPPORTED`, `INTERNAL`).

Registries support lookup by ID, file extension (case-insensitive, leading dot
optional), and path (exact filename first, then extension). `LanguageInfo`
returns owned metadata to safe callers.

## Document provider contract

```rust
pub trait DocumentProvider: Send + Sync {
    fn length(&self, document: u64, version: u64) -> Result<u64, DocumentError>;
    fn read(
        &self,
        document: u64,
        version: u64,
        offset: u64,
        buffer: &mut [u8],
    ) -> Result<usize, DocumentError>;
}
```

The runtime does not need to own a second document copy: implement this trait
over the editor's authoritative rope/snapshots. `(document, version)` selects
an immutable version. `read` copies up to `buffer.len()` bytes from `offset` and
may return a short read at end-of-document. Unknown document/version returns
`DocumentNotFound`/`VersionNotFound`; offsets past the end return
`InvalidRange`. Providers may be called concurrently from syntax worker threads
and must synchronize internally.

`PluginRuntime::new()` installs `InMemoryDocumentProvider`, accessible via
`register_document(document, version, bytes)`; `set_document_provider` (alias
`register_document_provider`) installs a custom provider and makes the
in-memory convenience registration return `InvalidState`.

## Safe app API

`PluginRuntime` hides all raw FFI:

- manifests: `discover_manifest`, `load_manifest`, `load_plugins_dir`,
  `PluginManifest`
- lifecycle: `activate`, `activate_eager`, `activate_all`, `activation_order`,
  `deactivate`, `shutdown`
- queries: `plugins`, `plugin`, `languages`, `find_language`,
  `find_language_by_id`, `find_language_by_extension`, `find_language_by_path`
- host services: `syntax_service`, `require_syntax_service`, `logs`,
  `clear_logs`, document provider/document registration
- syntax wrapper: `SyntaxService::create_session` returns a `SyntaxSession`
  bound to the document; `apply_edit(SyntaxEdit)` sends a delta;
  `highlight(version, byte_range)` invokes the plugin's C sink through an
  internal collector and returns owned `HighlightBatch { spans, names }` with
  `name_for(&span)`; dropping `SyntaxSession` calls `destroy_session`.
  `SyntaxService` is cloneable and `Send + Sync`; create one session per worker
  or synchronize a shared session.

## App integration

`app` depends on `runtime` and `editor` (plus GPUI) and has no direct
dependency on `syntax`, language plugin crates, `abi`, or the generator-only
`wrapper` crate.

- `main` parses the required `--plugins <dir>` startup option and threads the
  user-supplied plugin directory to the shell/highlighter.
- `SyntaxHighlighter` owns a `PluginRuntime` and an `Arc<AppDocumentProvider>`,
  registers the provider with `register_document_provider`, calls
  `load_plugins_dir(plugin_dir)` and `activate_all()`, and keeps the safe
  `SyntaxService`. The runtime lives for the shell lifetime and shuts down on
  drop. The checked-in `plugins/` tree contains `syntax/` plus the language
  plugins grouped under `plugins/langs/<language>/`, each with its own
  `plugin.toml` manifest.
- `AppDocumentProvider` implements `DocumentProvider` over bounded immutable
  persistent `editor::Rope` snapshots keyed by `(document id, version)`. It
  serves length and arbitrary byte-range reads from syntax workers without
  storing full text strings.
- Highlighting uses `SyntaxSession::highlight(version, range)` and maps
  `HighlightBatch` names to app `TokenClass` values. Missing services,
  activation failures, and plugin errors clear spans and render plain text.

## Threading

Host state uses `RwLock`/`Mutex` and `Arc`; document providers are
`Send + Sync`. Syntax plugins may call `document_length`/`document_read` from
worker threads; the runtime clones the provider handle under a short lock and
does not hold registry locks during provider calls. A syntax service may be
called from multiple threads; the plugin must synchronize its own instance
state. A `SyntaxSession` owns its handle and is not shared.

## Failure model

- Manifest parse/validation: `RuntimeError::Manifest` (bad TOML subset, missing
  or unknown keys, invalid IDs/versions/kinds).
- API/ABI mismatch: `RuntimeError::AbiMismatch` with subject, expected, found
  values; covers API version, descriptor/struct sizes, ABI major/minor,
  grammar ABI range.
- Dynamic loading: `LibraryLoad` (load failure), `MissingSymbol` (no
  `manja_plugin_descriptor_v1`).
- Descriptor fields: `InvalidDescriptor { plugin, field, message }`;
  manifest/descriptor disagreement: `ManifestMismatch`.
- Registry/lifecycle: `DuplicatePlugin`, `DuplicateLanguage`,
  `DuplicateSyntaxService`, `UnknownPlugin`, `MissingDependency`,
  `DependencyCycle { chain }`, `ActivationFailed { plugin, status }`,
  `DeactivationFailed`, `InvalidState`, `InvalidArgument`.
- Plugin calls: `PluginStatus { plugin, operation, status }` carries the raw
  `ManjaStatus` code. Host callbacks return ABI status codes and never panic
  across the boundary; plugin callbacks are expected to be panic-free C ABI
  functions.

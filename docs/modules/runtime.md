# Plugin runtime

`runtime` is the dynamic C-ABI plugin host. It discovers `plugin.toml`
manifests, validates descriptors, loads dynamic libraries with `libloading`,
owns loaded libraries plus the generic service registry, exposes the generic
`PluginService<S>` compute handle to the app, and drives the host-plugin
lifecycle. It is language-agnostic: there is no language registry, language
metadata type, language handler, or language lookup API in runtime. It also
contains no syntax-specific or document-specific service client wrappers and
does not re-export generated ABI service types except the shared runtime
surface. There are no statically linked or built-in plugin descriptors.
`abi/plugin.v1.toml` is the single hand-written ABI schema; `wrapper` is a
generator-only tool that renders `include/manja/plugin.h` and the generated
`abi` contract crate: types, constants, descriptor helpers, generated service
vtables/calls/replies, generic service handles, and host/plugin glue.

## ABI expectations

All functions use the C calling convention. Every extensible struct starts with
`struct_size` and carries `abi_major` / `abi_minor`. ABI v1 is append-only within
major version 1. This runtime requires:

- plugin descriptor: exact v1 `struct_size`, `abi_major == 1`,
  `abi_minor <= 1`;
- service vtables (syntax, document, language): exact v1 `struct_size`, same
  ABI major/minor, and required function pointers non-null as declared by the
  generated descriptor `require` rules;
- strings are borrowed UTF-8 byte slices; arrays are borrowed for the call.
  The host copies every retained string, array entry, bracket pair, and query
  source into its own storage where conversion is requested by a plugin or app;
- `activate` is required; `deactivate` may be null;
- plugin IDs are non-empty `[A-Za-z0-9_.-]`; versions are `major.minor.patch`
  semver (optional `-pre` / `+build`).

Language descriptor validation (`struct_size`, ABI version, IDs, extensions,
query UTF-8, grammar ABI version/pointer) belongs to the app resolver and syntax
plugin that consume it; runtime only validates and stores the language service
vtable generically. Parsed language plugins and the syntax plugin validate
grammar compatibility at use time (tree-sitter compatible range 13..=15;
`PluginAbi::GRAMMAR_ABI_VERSION` is 15).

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
  callback function-pointer aliases, including `ManjaLanguageCatalogV1` passed
  to syntax session creation.
- `crates/abi/src/consts.rs`: `PluginAbi`/`ManjaStatus` constants and
  `EMPTY_STRING`.
- `crates/abi/src/lib.rs`: crate re-exports, the generic `ManjaSession` handle
  alias, `ManjaString` helpers, descriptor `empty`/`new` constructors, and the
  descriptor export macro.
- `crates/abi/src/glue.rs`: `HostHandler` + `HostGlue<H>::build/with_handler`
  returning `ManjaHostApiV1`, plus generated service glue such as
  `SyntaxServiceHandler`/`SyntaxServiceGlue<H>`,
  `DocumentServiceHandler`/`DocumentServiceGlue<H>`, and
  `LanguageServiceHandler`/`LanguageServiceGlue<H>`. Service request and reply
  types are generated enums (`SyntaxCall`/`SyntaxReply`,
  `DocumentCall`/`DocumentReply`, `LanguageCall`/`LanguageReply`), and the
  generic `ServiceVtable` trait generates `compute` dispatch from a call to the
  service vtable and a reply. Runtime calls only `ServiceVtable::compute`.
  Trampolines cast the raw context to `H`, dispatch to the handler, and contain
  panics: i32 callbacks return `MANJA_ERR_INTERNAL`, void callbacks (`log`,
  `destroy_session`) swallow the panic. Builders are `unsafe`; the context must
  point to a live, aligned `H` for as long as any returned callback can run, and
  `H` must be `Sync` if callbacks overlap across threads.
- `crates/abi/src/service.rs`: generated `ServiceEntrySource`,
  `ServiceErrorFactory`, and the cloneable `PluginService<S, E>` handle. The
  runtime implements the source/error traits and aliases
  `runtime::PluginService<S>` to `abi::PluginService<S, RuntimeError>`.

The glue deliberately stops at callback dispatch and call/reply marshalling;
validation, registry, manifest, and syntax parsing logic stay hand-written.

## Manifest format

`plugin.toml` has one `[plugin]` table:

```toml
[plugin]
id = "demo.language"
version = "1.2.3"
api_version = "1.0"
kind = "language"          # language | syntax | mixed | general | document
entry = "libdemo.so"       # relative to manifest directory or absolute
activation = "explicit"    # eager | lazy | explicit (default explicit)
dependencies = ["core"]    # optional, default []
extensions = ["demo"]      # optional plugin-specific tags
```

Manifests are parsed as TOML via `serde` + `toml` into typed structures with
unknown fields rejected. `api_version` accepts `major`, `major.minor`, or
semver and must be compatible with the host ABI (same major, minor no newer
than host). `PluginManifest` parses and validates without loading code;
`PluginRuntime::discover_manifest` does the same and rejects API mismatches
before any library is loaded. Manifest ID/version must match the descriptor
exported by the library.

## Lifecycle

1. Load plugins with `load_manifest` for one `plugin.toml`, or
   `load_plugins_dir(dir)` to recursively discover plugin directories
   containing `plugin.toml` in deterministic sorted order (for example
   `plugins/syntax/plugin.toml` and `plugins/langs/<language>/plugin.toml`).
   Loading parses the manifest, checks API compatibility, loads the cdylib,
   validates the descriptor, checks duplicate plugin IDs, and registers the
   plugin inactive. In-process host plugins register through
   `register_host_plugin(manifest, Arc<dyn HostPlugin>)` into the same registry
   and lifecycle. Loading does not auto-activate.
2. Activate explicitly with `activate(id)`, or `activate_eager()` for plugins
   whose manifest says `eager`, or `activate_all()` in registration order.
   Dependencies activate first in declaration order; missing dependencies,
   cycles, and duplicate IDs return structured `RuntimeError` values. `lazy`
   and `explicit` plugins stay inactive until requested or needed by a
   dependent. `activation_order(id)` previews dependency order.
3. During `activate`, plugins register their service vtable (language, syntax,
   document, or future service) with the host through the generated
   registration callback. Language plugins register a `ManjaLanguageServiceV1`
   through `register_language_service`; multiple language services may be active.
   Activation failure removes all contributions registered by that plugin.
4. `deactivate(id)` rejects deactivating a plugin with active dependents; on
   success it deactivates the plugin, removes all service entries registered by
   that plugin, marks retained handles unavailable, and clears active state.
5. `shutdown()` deactivates active plugins in reverse activation order, clears
   all registrations, and is idempotent. `Drop` calls `shutdown`.

No explicit plugin unload or hot reload API exists. A `PluginRecord` owns
either a `PluginLoader` with the loaded `libloading::Library` and validated
descriptor metadata, or an in-process `Arc<dyn HostPlugin>`; both use the same
registration, activation ordering, cleanup, and shutdown flow. Descriptor
pointers, callbacks, and grammar pointers remain valid while the runtime owns
the record. Failed loads and validation leave no partial registration.

## Host callbacks and service registry

`ManjaHostApiV1` callbacks are struct-associated `unsafe extern "C"` functions
stored in `HostContext`; no free functions implement host behavior.

- `log`: appends `LogEntry { level, plugin_id, message }`.
- `register_language_service`: validates and copies a `ManjaLanguageServiceV1`
  vtable into the generic service registry as a multiple-provider service. No
  language descriptor is copied or indexed by runtime; the language plugin owns
  its immutable static descriptor or handler state.
- `register_syntax_service`: validates/copies the syntax vtable into the generic
  registry; syntax is singleton, so a second active registration returns
  `MANJA_ERR_ALREADY_EXISTS`.
- `register_document_service`: validates/copies the document service vtable into
  the same generic registry; document is singleton, so a second registration
  returns `MANJA_ERR_ALREADY_EXISTS`.
- `document_length` / `document_read`: route through the registered document
  service's generated `DocumentCall`/`DocumentReply` dispatch; errors map to ABI
  status codes (`INVALID_STATE` when absent, `NOT_FOUND`, `INVALID_ARGUMENT`,
  `INTERNAL`).

There is no host language lookup callback and no runtime language storage.
Language descriptor resolution and path matching live in the app; injected
language resolution inside the syntax plugin uses the descriptor catalog passed
to session creation.

## Generic service registry and PluginService<S>

All plugin services share one generic registry keyed by the schema-generated
service marker type `S` (`TypeId`). Entries store plugin identity, a stable host
API pointer, and a type-erased validated vtable; there is no optional owner
retention or language-specific storage. `ServiceVtable::MULTIPLE` controls
whether multiple providers are allowed: language services allow multiple
ordered providers, while syntax and document services are singleton. Removed
entries are deactivated and dropped immediately; existing handles report
`is_available() == false`.

`PluginRuntime` exposes:

- `service::<S>() -> Option<PluginService<S>>`: first active handle.
- `services::<S>() -> Vec<PluginService<S>>`: active handles in registration
  order.
- `require_service::<S>() -> Result<PluginService<S>, RuntimeError>`:
  invalid-state error when absent.

`PluginService<S>` is generated in `abi` and exposes only:

- `plugin_id() -> &str`
- `is_available() -> bool`
- `compute(&self, call: S::Call) -> Result<S::Reply, RuntimeError>`

Runtime validates the vtable at registration, checks active state, looks up the
matching type-erased vtable, and calls the generated
`ServiceVtable::compute` dispatch. Status codes map to
`RuntimeError::PluginStatus`; there are no syntax-specific, document-specific,
or language-specific runtime service methods or fallbacks.

## Language, syntax, and document services

Language plugins implement `ManjaLanguageServiceV1` with a plugin-owned
`instance` and a `descriptor` callback returning a borrowed static
`ManjaLanguageDescriptorV1` pointer; they register it with
`host->register_language_service`. App `LanguageResolver` enumerates active
`PluginService<abi::LanguageService>` handles, calls
`LanguageCall::Descriptor`, validates borrowed descriptors via
`ManjaLanguageDescriptorV1::to_rust`, and matches paths (exact filename first,
then case-insensitive extension). It builds `ManjaLanguageCatalogV1` containing
the resolved primary pointer and all valid active descriptor pointers for
injections, and sends it with `SyntaxCall::CreateSession`.

Document access is a plugin service, not a host-special provider API. The C
ABI defines `ManjaDocumentServiceV1` with plugin-owned `instance` plus
`length` and `read` callbacks, registered through
`host->register_document_service`. The generated `DocumentCall`/`DocumentReply`
enums wrap these calls, and `ServiceVtable` dispatches them through the generic
registry. The host validates and copies the vtable, keeps it for the plugin's
active lifetime, and routes `document_length`/`document_read` callbacks to it.
`(document, version)` selects an immutable version; `read` copies up to
`capacity` bytes from `offset`, may return a short read at end-of-document, and
rejects over-reporting or invalid ranges.

In-process host plugins implement the `HostPlugin` trait and receive a `HostApi`
whose `register_document_service` method installs the generated
`ManjaDocumentServiceV1` table. `app::documentplugin::DocumentPlugin` is one such
host plugin: it imports the generated document-service glue and status types
from `abi`, builds the vtable over `AppDocumentProvider`, and registers through
`PluginRuntime::register_host_plugin`. Host plugins use the same manifest,
activation, dependency, cleanup, and shutdown lifecycle as dynamic plugins.

## Safe runtime API

`PluginRuntime` hides raw FFI behind generic types:

- manifests: `discover_manifest`, `load_manifest`, `load_plugins_dir`,
  `PluginManifest`
- lifecycle: `register_host_plugin`, `activate`, `activate_eager`,
  `activate_all`, `activation_order`, `deactivate`, `shutdown`
- queries: `plugins`, `plugin`, `logs`
- services: `service::<S>`, `services::<S>`, `require_service::<S>`,
  `PluginService<S>` (`plugin_id`, `is_available`, `compute`), `clear_logs`

The app, not runtime, owns the syntax-specific safe wrappers built on
`PluginService<abi::SyntaxService>`: session handles using `abi::ManjaSession`,
incremental `SyntaxEdit` values, the highlight sink collector, and owned
`HighlightBatch`/`HighlightSpan` results. They map `create_session`,
`apply_edit`, `highlight`, and `destroy_session` to generated
`abi::SyntaxCall`/`abi::SyntaxReply` values and `compute` calls. Dropping an
app-owned syntax session sends the destroy call. The service handle is
cloneable and `Send + Sync`; create one session per worker or synchronize a
shared session.

## App integration

`app` depends on `editor`, `runtime`, and `abi` (plus GPUI) and has no direct
dependency on `syntax`, language plugin crates, or the generator-only `wrapper`
crate. `app` uses generated `abi` call/reply/vtable/glue types directly while
keeping plugin-specific safe wrappers owned by the app.

- `main` parses the required `--plugins <dir>` startup option and threads the
  user-supplied plugin directory to the shell/highlighter.
- `SyntaxHighlighter` owns a `PluginRuntime` and an `Arc<AppDocumentProvider>`,
  registers `DocumentPlugin` via `register_host_plugin`, explicitly activates
  `document.app`, calls `load_plugins_dir(plugin_dir)` and `activate_all()`,
  and obtains a `PluginService<abi::SyntaxService>` via
  `service::<abi::SyntaxService>()`. The runtime lives for the shell lifetime
  and shuts down on drop. The checked-in `plugins/` tree contains
  `plugins/syntax/` plus the language plugins grouped under
  `plugins/langs/<language>/`, each with its own `plugin.toml` manifest.
- `AppDocumentProvider` owns bounded immutable persistent `editor::Rope`
  snapshots keyed by `(document id, version)` and implements the generated
  `abi::DocumentServiceHandler`; `DocumentPlugin` exposes it as the host
  `document.app` document plugin through generated `DocumentServiceGlue` and
  `ManjaDocumentServiceV1`. It never stores full text strings.
- `LanguageResolver` queries active `abi::LanguageService` handles and passes a
  live `ManjaLanguageCatalogV1` to `SyntaxSession::create`.
- Highlighting drives the app-owned syntax session wrapper's `highlight`
  method, which sends `SyntaxCall::Highlight` through the generic service and
  maps the returned app-owned `HighlightBatch` names to app `TokenClass`
  values. Missing services, activation failures, and plugin errors clear spans
  and render plain text.

## Threading

Host state uses `RwLock`/`Mutex` and `Arc`; service entries hold stable host API
pointers and type-erased validated vtables, while app document handlers are
`Send + Sync` and referenced by stable pointers owned by the plugin record.
Syntax plugins may call `document_length`/`document_read` from worker threads;
the runtime clones the active document service guard under a short lock and
does not hold registry locks during callback calls. A service may be called
from multiple threads; the plugin must synchronize its own instance state. An
app-owned `SyntaxSession` owns its `ManjaSession` handle and is not shared.

## Failure model

- Manifest parse/validation: `RuntimeError::Manifest` (invalid TOML, missing
  or unknown keys/tables, invalid IDs/versions/kinds).
- API/ABI mismatch: `RuntimeError::AbiMismatch` with subject, expected, found
  values; covers API version, descriptor/struct sizes, ABI major/minor.
- Dynamic loading: `LibraryLoad` (load failure), `MissingSymbol` (no
  `manja_plugin_descriptor_v1`).
- Descriptor fields: `InvalidDescriptor { plugin, field, message }`;
  manifest/descriptor disagreement: `ManifestMismatch`.
- Registry/lifecycle: `DuplicatePlugin`, `UnknownPlugin`, `MissingDependency`,
  `DependencyCycle { chain }`, `ActivationFailed { plugin, status }`,
  `DeactivationFailed`, `InvalidState`, `InvalidArgument`.
- Service calls: `PluginStatus { plugin, operation, status }` carries the raw
  `ManjaStatus` code. Host callbacks return ABI status codes and never panic
  across the boundary; plugin callbacks are expected to be panic-free C ABI
  functions.

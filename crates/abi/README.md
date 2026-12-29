# abi

Generated Rust contract crate for the Manja plugin C ABI. Do not edit files
under `src/` or `tests/` by hand; edit `abi/plugin.v1.toml` and run
`cargo run -p wrapper -- generate`.

The crate contains:

- `src/types.rs`: all `#[repr(C)]` ABI structs, marker structs, aliases, and
  function-pointer callback aliases matching `include/manja/plugin.h`, plus
  owned descriptor types (`BracketPairInfo`, `PluginDescriptor`,
  `LanguageDescriptor`, `SyntaxService`, `DocumentService`, `LanguageService`)
  deriving `macros::{Validate, Require}` with emitted `#[validate(...)]` and
  `#[require(...)]` container/field attributes, `AbiError`, the generic
  `ServiceVtable` trait with its schema-derived `MULTIPLE: bool` constant, and
  the generated `SyntaxCall`/`SyntaxReply`,
  `DocumentCall`/`DocumentReply`, and `LanguageCall`/`LanguageReply` service
  enums (`LanguageReply::Descriptor` carries a raw pointer). Session handles
  use the generic `ManjaSession = u64` alias
- `src/consts.rs`: `PluginAbi` and `ManjaStatus` associated constants,
  including `PluginAbi::ENTRY_SYMBOL` and `PluginAbi::HEADER`, plus
  `EMPTY_STRING`, `MAX_STRING_BYTES`, and `MAX_ARRAY_ITEMS`
- `src/lib.rs`: crate root re-exports, `ManjaString` helpers, descriptor
  `empty()`/`new()` constructors, and the `export_plugin_descriptor!` macro
- `src/convert.rs`: generated schema-driven conversion with `to_rust()` on
  descriptor ABI structs (calling the derive-generated `validate()` and
  `require()` methods), per-field `copy_*` helpers, `AbiError`
  status/plugin-context methods, `AbiConvert` string/array/callback helpers,
  and generic `ServiceVtable::compute` dispatch for `SyntaxService`,
  `DocumentService`, and `LanguageService` (missing callback ->
  `INVALID_ARGUMENT`, except best-effort `DestroySession` -> `Ok(Done)`;
  missing callback status errors pass through; buffer replies cap at
  `MAX_STRING_BYTES` with `LIMIT` and truncate to capacity; pointer out replies
  initialize with `std::ptr::null()` or `std::ptr::null_mut()`).
  `LanguageService` sets `MULTIPLE = true` and `LanguageCall::Descriptor`
  returns a borrowed descriptor pointer from `LanguageReply::Descriptor`. The
  `macros` proc-macro crate expands the owned descriptor validation and
  required-callback checks emitted by `wrapper` as `#[validate(...)]` /
  `#[require(...)]` attributes in `types.rs`
- `src/glue.rs`, `src/syntaxglue.rs`, `src/documentserviceglue.rs`, and
  `src/languageserviceglue.rs`: generated glue with `HostHandler`/`HostGlue<H>`
  for host callback tables, `SyntaxServiceHandler`/`SyntaxServiceGlue<H>` for
  plugin syntax vtables, `DocumentServiceHandler`/`DocumentServiceGlue<H>` for
  plugin document service vtables, and
  `LanguageServiceHandler`/`LanguageServiceGlue<H>` for language service
  vtables. Trampolines dispatch through the raw context pointer and catch
  panics (`MANJA_ERR_INTERNAL` for i32 callbacks, guarded ignore for void
  callbacks)
- `src/service.rs`: generated generic service handle layer with
  `ServiceEntrySource`, `ServiceErrorFactory`, and cloneable
  `PluginService<S, E>`. The host runtime wires its own entry source and error
  factory onto the generated `ServiceVtable::compute` dispatch without the
  ABI crate depending on runtime types
- `tests/contract.rs` and helper modules under `tests/contract/`: generated
  integration tests covering constants/header/statuses, struct layout and
  derives, `ManjaString`/`ManjaByteRange`/descriptor helpers, descriptor
  conversion/validation/require rules, every host, syntax-service,
  document-service, and language-service callback dispatch, generic
  `ServiceVtable::compute` for every syntax/document/language call variant
  (including `LanguageCall::Descriptor` -> `LanguageReply::Descriptor`),
  schema-derived `ServiceVtable::MULTIPLE` true/false flags, `PluginService`
  clone/destroy reference lifetime, dispatch,
  inactive/type-mismatch/status errors against mock `ServiceEntrySource` and
  `ServiceErrorFactory` implementations, `ManjaSession` alias layout, missing
  callback/status/buffer-limit paths, null-context handling, panic
  containment, and the descriptor export macro symbol.

All test code lives outside `src/` in the crate's `tests/` folder. `abi` has no
runtime dependencies beyond the `macros` proc-macro crate used to expand the
owned descriptor `Validate`/`Require` derives, and is not a dependency of
`wrapper`.

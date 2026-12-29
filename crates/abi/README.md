# abi

Generated Rust contract crate for the Manja plugin C ABI. Do not edit files
under `src/` or `tests/` by hand; edit `abi/plugin.v1.toml` and run
`cargo run -p wrapper -- generate`.

The crate contains:

- `src/types.rs`: all `#[repr(C)]` ABI structs, marker structs, aliases, and
  function-pointer callback aliases matching `include/manja/plugin.h`, plus
  owned descriptor types (`BracketPairInfo`, `PluginDescriptor`,
  `LanguageDescriptor`, `SyntaxService`, `DocumentService`) and `AbiError`
- `src/consts.rs`: `PluginAbi` and `ManjaStatus` associated constants,
  including `PluginAbi::ENTRY_SYMBOL` and `PluginAbi::HEADER`, plus
  `EMPTY_STRING`, `MAX_STRING_BYTES`, and `MAX_ARRAY_ITEMS`
- `src/lib.rs`: crate root re-exports, `ManjaString` helpers, descriptor
  `empty()`/`new()` constructors, and the `export_plugin_descriptor!` macro
- `src/convert.rs`: generated schema-driven conversion with `to_rust()` on
  descriptor ABI structs, per-field `copy_*` helpers, one `validate()` and one
  `require()` per owned descriptor type, `AbiError` status/plugin-context
  methods, and `AbiConvert` string/array/callback helpers
- `src/glue.rs`, `src/syntaxglue.rs`, and `src/documentserviceglue.rs`:
  generated glue with `HostHandler`/`HostGlue<H>` for host callback tables,
  `SyntaxServiceHandler`/`SyntaxServiceGlue<H>` for plugin syntax vtables, and
  `DocumentServiceHandler`/`DocumentServiceGlue<H>` for plugin document service
  vtables. Trampolines dispatch through the raw context pointer and catch
  panics (`MANJA_ERR_INTERNAL` for i32 callbacks, guarded ignore for void
  callbacks)
- `tests/contract.rs` and helper modules under `tests/contract/`: generated
  integration tests covering constants/header/statuses, struct layout and
  derives, `ManjaString`/`ManjaByteRange`/descriptor helpers, descriptor
  conversion/validation/require rules, every host, syntax-service, and
  document-service callback dispatch, null-context handling, panic
  containment, and the descriptor export macro symbol.

All test code lives outside `src/` in the crate's `tests/` folder. `abi` has no
runtime dependencies and is not a dependency of `wrapper`.

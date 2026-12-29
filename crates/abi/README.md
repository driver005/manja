# abi

Generated Rust contract crate for the Manja plugin C ABI. Do not edit files
under `src/` by hand; edit `abi/plugin.v1.toml` and run
`cargo run -p wrapper -- generate`.

The crate contains:

- `src/types.rs`: all `#[repr(C)]` ABI structs, marker structs, aliases, and
  function-pointer callback aliases matching `include/manja/plugin.h`
- `src/consts.rs`: `PluginAbi` and `ManjaStatus` associated constants,
  including `PluginAbi::ENTRY_SYMBOL` and `PluginAbi::HEADER`, plus
  `EMPTY_STRING`
- `src/lib.rs`: crate root re-exports, `ManjaString` helpers, descriptor
  `empty()`/`new()` constructors, and the `export_plugin_descriptor!` macro
- `src/glue.rs` and `src/syntaxglue.rs`: generated glue with
  `HostHandler`/`HostGlue<H>` for host callback tables and
  `SyntaxServiceHandler`/`SyntaxServiceGlue<H>` for plugin syntax vtables.
  Trampolines dispatch through the raw context pointer and catch panics
  (`MANJA_ERR_INTERNAL` for i32 callbacks, guarded ignore for void callbacks).

`abi` has no runtime dependencies and is not a dependency of `wrapper`.

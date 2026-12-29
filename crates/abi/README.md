# abi

Generated Rust contract crate for the Manja plugin C ABI. Do not edit files
under `src/` by hand; edit `abi/plugin.v1.toml` and run
`cargo run -p wrapper -- generate`.

The crate contains:

- `#[repr(C)]` ABI structs and function-pointer callback aliases matching
  `include/manja/plugin.h`
- `PluginAbi` and `ManjaStatus` associated constants, including
  `PluginAbi::ENTRY_SYMBOL` and `PluginAbi::HEADER`
- `ManjaString` helpers, `EMPTY_STRING`, descriptor `empty()`/`new()`
  constructors, and the `export_plugin_descriptor!` macro
- Generated glue: `HostHandler`/`HostGlue<H>` for host callback tables and
  `SyntaxServiceHandler`/`SyntaxServiceGlue<H>` for plugin syntax vtables.
  Trampolines dispatch through the raw context pointer and catch panics
  (`MANJA_ERR_INTERNAL` for i32 callbacks, guarded ignore for void callbacks).

`abi` has no runtime dependencies and is not a dependency of `wrapper`.

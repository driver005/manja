# wrapper

Generator-only crate for the Manja plugin ABI. It reads the hand-written schema
at `abi/plugin.v1.toml` and renders:

- `include/manja/plugin.h` (C ABI for non-Rust plugins)
- `crates/abi/src/lib.rs` (Rust `#[repr(C)]` types, constants, helpers, macro)
- `crates/abi/src/glue.rs` (generated `HostHandler`/`HostGlue` and
  `SyntaxServiceHandler`/`SyntaxServiceGlue` trampolines)
- `crates/abi/src/tests.rs` (generated layout, constants, and glue tests)

```sh
cargo run -p wrapper -- generate
cargo run -p wrapper -- check
cargo run -p wrapper -- check --root /path/to/workspace
```

`generate` writes deterministic files with `// @generated` headers and no
timestamps. `check` fails if any checked-in output differs or is missing.
Generator logic lives in struct methods; only `fn main` is a free function in
production code. Dependencies (`serde`, `toml`) are generator-only and are not
dependencies of `abi`, runtime, or plugins.

Schema sections: `constants` (`PluginAbi`/C macros), `status_codes`
(`ManjaStatus`/C macros), `aliases`, `callbacks` (function-pointer typedefs),
`structs` (exact field order, derives, helper templates), and `interfaces`
(callback field to handler trait/glue mapping, panic policy).

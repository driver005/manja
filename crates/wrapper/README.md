# wrapper

Generator-only crate for the Manja plugin ABI. It reads the hand-written schema
at `abi/plugin.v1.toml` and renders:

- `include/manja/plugin.h` (C ABI for non-Rust plugins)
- `crates/abi/src/lib.rs`, `crates/abi/src/types.rs`, and
  `crates/abi/src/consts.rs`: crate root with helper impls and export macro,
  all Rust type declarations (ABI structs, marker structs, aliases, callback
  aliases), and all constants (`PluginAbi`, `ManjaStatus`, `EMPTY_STRING`)
- `crates/abi/src/glue.rs` and `crates/abi/src/syntaxglue.rs` (generated
  `HostHandler`/`HostGlue` and `SyntaxServiceHandler`/`SyntaxServiceGlue`
  trampolines; one behavior-bearing struct per file)
- `crates/abi/src/tests.rs` and per-helper test modules (generated layout,
  constants, descriptor export, and glue tests)

```sh
cargo run -p wrapper -- generate
cargo run -p wrapper -- check
cargo run -p wrapper -- check --root /path/to/workspace
```

`generate` writes deterministic files with `// @generated` headers and no
timestamps, and removes stale generated `.rs` files under the ABI crate source
tree that are no longer emitted. `check` fails if any checked-in output
differs, is missing, or has a stale generated `.rs` file beside it.
Generator logic lives in struct methods; only `fn main` is a free function in
production code. Dependencies (`serde`, `toml`, `proc-macro2`, `quote`, `syn`,
`prettyplease`) are generator-only and are not dependencies of `abi`, runtime,
or plugins.

Rust output pipeline: `emit::rust`, `emit::glue`, and `emit::tests` build
`proc_macro2::TokenStream` values with `quote!` and `format_ident!`. The shared
`RustSupport::finish` helper parses the tokens into a `syn::File`, renders via
`prettyplease::unparse`, and prepends the `// @generated` header. `Generator`
then passes the Rust source through the workspace's pinned `rustfmt` (edition
2024 plus `rustfmt.toml`) as the final normalization step so `cargo fmt --all
--check` and `wrapper check` stay stable. The C header emitter instead writes
directly through `SourceWriter`, an append-only `push_str`/newline wrapper, so
no formatting macros emit lines.

Schema sections: `constants` (`PluginAbi`/C macros), `status_codes`
(`ManjaStatus`/C macros), `aliases`, `callbacks` (function-pointer typedefs),
`structs` (exact field order, derives, helper templates), and `interfaces`
(callback field to handler trait/glue mapping, panic policy).

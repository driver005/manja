# wrapper

Generator-only crate for the Manja plugin ABI. It reads the hand-written schema
at `abi/plugin.v1.toml` and renders:

- `include/manja/plugin.h` (C ABI for non-Rust plugins)
- `crates/abi/src/lib.rs`, `crates/abi/src/types.rs`, and
  `crates/abi/src/consts.rs`: crate root with helper impls and export macro,
  all Rust type declarations (ABI structs, marker structs, aliases, callback
  aliases, owned descriptor types, `AbiError`), and all constants (`PluginAbi`,
  `ManjaStatus`, `EMPTY_STRING`, string/array conversion limits)
- `crates/abi/src/convert.rs`: schema-driven `to_rust()` descriptor
  conversion, generated `copy_*` field helpers, single `validate()` and
  `require()` methods per owned descriptor type, and `AbiConvert`/`AbiError`
  helpers
- `crates/abi/src/glue.rs`, `crates/abi/src/syntaxglue.rs`, and
  `crates/abi/src/documentserviceglue.rs` (generated `HostHandler`/`HostGlue`,
  `SyntaxServiceHandler`/`SyntaxServiceGlue`, and
  `DocumentServiceHandler`/`DocumentServiceGlue` trampolines; one
  behavior-bearing struct per file)
- `crates/abi/tests/contract.rs` and helper modules under
  `crates/abi/tests/contract/` (integration tests for layout, derives,
  constants, header coupling, string/descriptor helpers, conversion,
  validation/require rules, glue dispatch, null context handling, panic
  containment, and the descriptor export macro)

```sh
cargo run -p wrapper -- generate
cargo run -p wrapper -- check
cargo run -p wrapper -- check --root /path/to/workspace
```

`generate` writes deterministic files with `// @generated` headers and no
timestamps, and removes stale generated `.rs` files under both the ABI crate
source tree and test tree that are no longer emitted. `check` fails if any
checked-in output differs, is missing, or has a stale generated `.rs` file
beside it. Generator logic lives in struct methods; only `fn main` is a free
function in production code. Dependencies (`serde`, `toml`, `proc-macro2`,
`quote`, `syn`, `prettyplease`) are generator-only and are not dependencies of
`abi`, runtime, or plugins.

Rust output pipeline: `emit::rust`, `emit::convert`, `emit::glue`, and
`emit::contract` build `proc_macro2::TokenStream` values with `quote!` and
`format_ident!`. The shared
`RustSupport::finish` helper parses the tokens into a `syn::File`, renders via
`prettyplease::unparse`, and prepends the `// @generated` header. `Generator`
then passes the Rust source through the workspace's pinned `rustfmt` (edition
2024 plus `rustfmt.toml`) as the final normalization step so `cargo fmt --all
--check` and `wrapper check` stay stable. The C header emitter instead writes
directly through `SourceWriter`, an append-only `push_str`/newline wrapper, so
no formatting macros emit lines.

Generator integration tests live under `crates/wrapper/tests/` split by
capability (`schema.rs`, `generator.rs`, `header.rs`, `cli.rs`, `rust.rs`,
`layout.rs`) with shared helper structs in `tests/support/`. All test code
lives outside `src/`; `src/emit/contract.rs` is production emitter code for the
generated contract tests.

Schema sections: `constants` (`PluginAbi`/C macros), `status_codes`
(`ManjaStatus`/C macros), `aliases`, `callbacks` (function-pointer typedefs),
`structs` (exact field order, derives, helper templates), `rust_structs`
(owned descriptor fields, copy kinds, validation/require rules, raw/context
field metadata, header validation target), and `interfaces` (callback field to
handler trait/glue mapping, panic policy).

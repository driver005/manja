# Repository rules

- Rust edition 2024, toolchain pinned in `rust-toolchain.toml`.
- One formatter: `rustfmt.toml`; run `cargo fmt --all --check`.
- Workspace clippy passes with warnings denied.
- **No free functions in production Rust code.** Behavior lives in inherent or
  trait methods on structs. Unavoidable exceptions:
  - `fn main()`.
  - C ABI entry points required by `include/manja/plugin.h`.
  - `#[test]` entry functions required by the Rust test harness.
- Public plugin ABI is plain versioned C ABI in `include/manja/plugin.h`.
  No Rust ABI, `abi_stable`, `stabby`, WASM, Lua, or process plugins.
- No plugin unloading or hot reload. Plugin libraries stay loaded for the
  process lifetime.
- No GPUI, Floem, or tree-sitter Rust types cross the C ABI.
- Crate names have no project prefix: `app`, `editor`, `syntax`, `languages`,
  `wrapper`, `runtime`.
- Keep one struct per file for behavior-bearing types.
- Files containing only type definitions with no custom functions belong
  together in their module's `types.rs`.
- All constants belong in the crate-level `src/consts.rs`. `const fn` methods
  and `static` items stay with their owning module.
- Keep file names to one word and avoid underscores.
- Do not repeat the parent module name in child file names (use `host/context.rs`, not `host/host_context.rs`).

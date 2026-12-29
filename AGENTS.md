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
- Everything the runtime exposes is a plugin/service plugin. Document
  providers, syntax services, languages, and future services use the same
  manifest, descriptor, activation, host-callback registration, and cleanup
  flow. Do not add host-special document provider registries or APIs.
- Crate names have no project prefix: `app`, `editor`, `syntax`, `wrapper`, `runtime`;
  language plugins use `<language>`.
- Keep one struct per file for behavior-bearing types.
- Enum canonical string parsing/display mappings use `strum` derive macros (`Display`, `EnumString`, `IntoStaticStr`) with `serialize` attributes; do not hand-write `match self` enum-to-string or string-to-enum functions.
- Every production struct provides a `new` constructor and a consuming
  `destroy(self)` method for explicit removal/cleanup. Pure value structs may
  use a no-op `destroy(self)`; `Drop` remains a fallback and cleanup must be
  safe if both run. Generated ABI structs, test code, and test fixtures are
  exempt.
- Keep exactly one `src/types.rs` per crate at the crate root. Put plain
  data/value structs, plain enums, and type-only definitions there, including
  structs/enums whose only behavior is derives or boilerplate `new`/`destroy`
  (DTOs such as `TypeAliasDef`, enums such as `PluginKind`). Do not split those
  into one-file modules; one type per file is for behavior-bearing types with
  domain logic beyond `new`/`destroy`. Do not create nested `types.rs` files.
- Keep exactly one `src/consts.rs` per crate at the crate root. All constants
  belong there; `const fn` methods and `static` items stay with their owning
  module.
- Keep crate errors in one `src/error.rs` or one `src/error/` folder at the
  crate root; do not scatter error modules through other folders.
- Do not keep a directory that contains only one file; fold its contents into
  the parent module.
- All test code lives outside `src/` in each crate's `tests/` folder. Keep one
  test file per source module/capability covering all of its functions and
  edge cases. `src/` may contain only thin `#[cfg(test)] #[path = "..."]`
  hooks when private access is required.
- Module declarations (`mod ...;`) and `pub use` / `pub(crate) use` re-exports
  belong at the top of each Rust file, never appended at the end.
- Keep file names to one word and avoid underscores.
- Do not repeat the parent module name in child file names (use `host/context.rs`, not `host/host_context.rs`).

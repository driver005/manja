# syntax upstream and license notes

First-party source in this crate is licensed GPL-3.0-or-later, matching the
workspace. No Zed source, Lapce application code, or GPL editor implementation
is copied here.

`syntax` builds as an `rlib` plus a `cdylib` C ABI plugin with ID
`syntax.tree-sitter`. It does not depend on any language plugin crate, the plugin runtime,
or GPUI. Language IDs, grammar pointers, and query text arrive only through the
`ManjaLanguageDescriptorV1` entries in the `ManjaLanguageCatalogV1` supplied by
the app to syntax session creation.

## Dependencies

| Crate | Exact version | Source | License | Role |
|---|---|---|---|---|
| `abi` | workspace path | first-party Manja crate | GPL-3.0-or-later | Generated C ABI type definitions, constants, and helpers generated from `abi/plugin.v1.toml` (matching `include/manja/plugin.h`) |
| `floem_rope` | `=0.3.0` | crates.io, https://github.com/lapce/floem (derived from xi-editor's rope) | Apache-2.0 | Rope type accepted via the pure-Rust `TextSnapshot` trait |
| `tree-sitter` | `=0.25.10` | official `tree-sitter/tree-sitter` | MIT | Parsing, `InputEdit`, `Query`/`QueryCursor`, streaming text callback, `TSLanguage` loading |
| `tree-sitter-highlight` | `=0.25.10` | official `tree-sitter/tree-sitter` | MIT | `HighlightConfiguration` validation/configuration for host-supplied highlight, injection, and locals queries |

## Test/dev grammar crates

Grammar crates are development-only fixtures for tests and benchmarks; the
production plugin receives grammar pointers from the host language plugin.
They are not linked into the syntax plugin path.

| Dev dependency | Exact version | License | Fixture use |
|---|---|---|---|
| `tree-sitter-rust` | `tree-sitter-rust = 0.24.2` | MIT | Rust highlight/injection/tag query and grammar fixtures |
| `tree-sitter-json` | `tree-sitter-json = 0.24.8` | MIT | ABI-14 grammar compatibility fixture |
| `tree-sitter-md` (default features off) | `tree-sitter-md = 0.5.4` | MIT | Markdown injection fixture |

Query assets in production are not duplicated here; they come from the host
language descriptor (including their MIT license notices in the owning
`plugins/langs/<language>/assets/licenses/` plugin crate). The fixture grammars use the MIT-licensed
official `tree-sitter-*` crates.

## Grammar ABI note

The host descriptor's `grammar_abi_version` is expected to be the plugin
contract value (`PluginAbi::GRAMMAR_ABI_VERSION`, 15). The actual `TSLanguage`
returned by `get_grammar` may report an older compatible tree-sitter grammar
ABI; validation uses tree-sitter's supported range
(`MIN_COMPATIBLE_LANGUAGE_VERSION..=LANGUAGE_VERSION`, currently 13 through
15) rather than requiring exact equality with 15. For example, the pinned JSON,
CSS, HTML, TOML, TypeScript/TSX, and YAML grammar crates report grammar ABI 14
and are accepted.

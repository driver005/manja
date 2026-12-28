# manja-syntax upstream and license notes

First-party source in this crate is licensed GPL-3.0-or-later, matching the
workspace. No Zed source, Lapce application code, or GPL editor implementation
is copied here.

## Dependencies

| Crate | Exact version | Source | License | Role |
|---|---|---|---|---|
| `manja-languages` | workspace path | first-party Manja crate | GPL-3.0-or-later | Language definitions, file associations, bundled query text and provenance |
| `floem_rope` | `=0.3.0` | crates.io, https://github.com/lapce/floem (derived from xi-editor's rope) | Apache-2.0 | Authoritative rope type accepted via the `TextSnapshot` trait |
| `tree-sitter` | `=0.25.10` | official `tree-sitter/tree-sitter` | MIT | Parsing, `InputEdit`, `Query`/`QueryCursor`, streaming text callback |
| `tree-sitter-highlight` | `=0.25.10` | official `tree-sitter/tree-sitter` | MIT | `HighlightConfiguration` (highlights/injections/locals validation and configuration) and contiguous `Highlighter` path |

## Grammar crates

Each grammar crate is an optional dependency gated by a same-named Cargo
feature (all enabled by default) and is loaded in `src/grammar.rs`. All are
MIT-licensed and are the official `tree-sitter-*` crates matching the query
provenance recorded in `crates/manja-languages/UPSTREAM.md`.

| Feature / grammar key | Exact crate version | License |
|---|---|---|
| `rust` | `tree-sitter-rust = 0.24.2` | MIT |
| `json` | `tree-sitter-json = 0.24.8` | MIT |
| `markdown` (`markdown`, `markdown_inline`) | `tree-sitter-md = 0.5.4` (default features off) | MIT |
| `toml` | `tree-sitter-toml-ng = 0.7.0` | MIT |
| `typescript` (`typescript`, `tsx`) | `tree-sitter-typescript = 0.23.2` | MIT |
| `python` | `tree-sitter-python = 0.25.0` | MIT |
| `yaml` | `tree-sitter-yaml = 0.7.2` | MIT |
| `bash` | `tree-sitter-bash = 0.25.1` | MIT |
| `javascript` | `tree-sitter-javascript = 0.25.0` | MIT |
| `css` | `tree-sitter-css = 0.23.2` | MIT |
| `html` | `tree-sitter-html = 0.23.2` | MIT |

Query assets are not duplicated here; they come from `manja-languages`
(including their MIT license notices under
`crates/manja-languages/assets/licenses/`).

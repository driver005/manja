# languages upstream and license notes

First-party source in this crate is licensed GPL-3.0-or-later, matching the
workspace. The crate depends on generated `abi` for the C ABI layout and on the
pinned official tree-sitter grammar crates so each Rust plugin descriptor's
`get_grammar` C ABI callback returns that grammar's official `TSLanguage*`
pointer. It does not depend on the runtime, syntax, app, or GPUI.

The query files under `assets/queries/` are unmodified copies of query files
from the official `tree-sitter-*` grammar crates/repositories listed below.
Each query is MIT-licensed; the corresponding upstream license text is bundled
under `assets/licenses/`. The `QuerySource` value attached to every bundled
query in `src/builtin.rs` records the same repository, crate version, commit,
upstream path, SPDX identifier, and local license file. The same file builds one
static `ManjaPluginDescriptorV1` (`language.<id>`) and one static
`ManjaLanguageDescriptorV1` per built-in language; activation registers that
language descriptor through the host API. The test suite asserts that every
descriptor string and provenance record is valid and that every bundled query
compiles against the grammar returned by its descriptor's `get_grammar`
callback.

## Bundled query assets

| Language id | Upstream repository | Crate / exact version | Commit | License | License copy |
|---|---|---|---|---|---|
| `rust` | https://github.com/tree-sitter/tree-sitter-rust | `tree-sitter-rust 0.24.2` | `e2bee853694a1d3e0f6ef308fe3674542fec95d7` | MIT | `assets/licenses/rust.LICENSE` |
| `json` | https://github.com/tree-sitter/tree-sitter-json | `tree-sitter-json 0.24.8` | `ee35a6ebefcef0c5c416c0d1ccec7370cfca5a24` | MIT | `assets/licenses/json.LICENSE` |
| `markdown` | https://github.com/tree-sitter-grammars/tree-sitter-markdown | `tree-sitter-md 0.5.4` | `41ff24a6c775492c543b09228aeb98d1cd2b3a0f` | MIT | `assets/licenses/md.LICENSE` |
| `markdown_inline` | https://github.com/tree-sitter-grammars/tree-sitter-markdown | `tree-sitter-md 0.5.4` | `41ff24a6c775492c543b09228aeb98d1cd2b3a0f` | MIT | `assets/licenses/md.LICENSE` |
| `toml` | https://github.com/tree-sitter-grammars/tree-sitter-toml | `tree-sitter-toml-ng 0.7.0` | `64b56832c2cffe41758f28e05c756a3a98d16f41` | MIT | `assets/licenses/toml.LICENSE` |
| `typescript`, `tsx` | https://github.com/tree-sitter/tree-sitter-typescript | `tree-sitter-typescript 0.23.2` | `f975a621f4e7f532fe322e13c4f79495e0a7b2e7` | MIT | `assets/licenses/typescript.LICENSE` |
| `python` | https://github.com/tree-sitter/tree-sitter-python | `tree-sitter-python 0.25.0` | `293fdc02038ee2bf0e2e206711b69c90ac0d413f` | MIT | `assets/licenses/python.LICENSE` |
| `yaml` | https://github.com/tree-sitter-grammars/tree-sitter-yaml | `tree-sitter-yaml 0.7.2` | `7708026449bed86239b1cd5bce6e3c34dbca6415` | MIT | `assets/licenses/yaml.LICENSE` |
| `bash` | https://github.com/tree-sitter/tree-sitter-bash | `tree-sitter-bash 0.25.1` | `a06c2e4415e9bc0346c6b86d401879ffb44058f7` | MIT | `assets/licenses/bash.LICENSE` |
| `javascript` | https://github.com/tree-sitter/tree-sitter-javascript | `tree-sitter-javascript 0.25.0` | `44c892e0be055ac465d5eeddae6d3e194424e7de` | MIT | `assets/licenses/javascript.LICENSE` |
| `css` | https://github.com/tree-sitter/tree-sitter-css | `tree-sitter-css 0.23.2` | `c0d581e32d183a536731ed6c3a72758b27e20411` | MIT | `assets/licenses/css.LICENSE` |
| `html` | https://github.com/tree-sitter/tree-sitter-html | `tree-sitter-html 0.23.2` | `5a5ca8551a179998360b4a4ca2c0f366a35acc03` | MIT | `assets/licenses/html.LICENSE` |

Per-language query files and upstream paths:

- `rust`: `queries/highlights.scm`, `queries/injections.scm`, `queries/tags.scm`
- `json`: `queries/highlights.scm`
- `markdown`: `tree-sitter-markdown/queries/highlights.scm`,
  `tree-sitter-markdown/queries/injections.scm`
- `markdown_inline`: `tree-sitter-markdown-inline/queries/highlights.scm`,
  `tree-sitter-markdown-inline/queries/injections.scm`
- `toml`: `queries/highlights.scm`
- `typescript` / `tsx`: `queries/highlights.scm`, `queries/locals.scm`,
  `queries/tags.scm` (shared by both grammars; `tsx` is a superset grammar and
  both queries compile against both handles)
- `python`: `queries/highlights.scm`, `queries/tags.scm`
- `yaml`: `queries/highlights.scm`
- `bash`: `queries/highlights.scm`
- `javascript`: `queries/highlights.scm`, `queries/injections.scm`,
  `queries/locals.scm`
- `css`: `queries/highlights.scm`
- `html`: `queries/highlights.scm`, `queries/injections.scm`

## Grammar crates

`languages` depends on the exact official grammar crate versions in the table
above so each built-in language plugin can expose the grammar's official
`TSLanguage*` pointer from its `ManjaLanguageDescriptorV1::get_grammar`
callback. `tree-sitter = 0.25.10` and `tree-sitter-highlight = 0.25.10` are
dev-dependencies used only to validate grammar ABI version 15 and compile every
bundled query in tests. All grammar crates are expected to match
`MANJA_GRAMMAR_ABI_VERSION` (15); see `crates/syntax/UPSTREAM.md` for syntax
crate notes.

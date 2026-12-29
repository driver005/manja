# markdown_inline language plugin upstream and license notes

First-party source in this crate is licensed GPL-3.0-or-later, matching the
workspace. The crate depends on generated `abi` for the C ABI layout and on the
pinned official tree-sitter grammar crate so the plugin descriptor's
`get_grammar` C ABI callback returns that grammar's official `TSLanguage*`
pointer. It does not depend on the runtime, syntax, app, GPUI, or any shared
language registry crate.

The query files under `assets/queries/` are unmodified copies of query files
from the official `tree-sitter-*` grammar crate/repository listed below.
Each query is MIT-licensed; the corresponding upstream license text is bundled
under `assets/licenses/`. The `QuerySource` value attached to every bundled
query in `src/consts.rs` records the same repository, crate version, commit,
upstream path, SPDX identifier, and local license file. The test suite asserts
that every descriptor string and provenance record is valid and that every
bundled query compiles against the grammar returned by the descriptor's
`get_grammar` callback.

## Bundled language

| Language id | Upstream repository | Crate / exact version | Commit | License | License copy |
|---|---|---|---|---|---|
| `markdown_inline` | https://github.com/tree-sitter-grammars/tree-sitter-markdown | `tree-sitter-md 0.5.4` | `41ff24a6c775492c543b09228aeb98d1cd2b3a0f` | MIT | `assets/licenses/md.LICENSE` |

## Bundled query assets

| Query | Local asset | Upstream path |
|---|---|---|
| `highlights` | `assets/queries/highlights.scm` | `tree-sitter-markdown-inline/queries/highlights.scm` |
| `injections` | `assets/queries/injections.scm` | `tree-sitter-markdown-inline/queries/injections.scm` |

## Grammar crate

This crate depends on `tree-sitter-md = { version = "=0.5.4", default-features = false }` so its language plugin exposes
the grammar's official `TSLanguage*` pointer from
`ManjaLanguageDescriptorV1::get_grammar`. `tree-sitter = 0.25.10` is a
dev-dependency used only to validate the grammar ABI version and compile every
bundled query in tests. Grammar version expectations follow
`MANJA_GRAMMAR_ABI_VERSION` (15); see `plugins/syntax/UPSTREAM.md` for syntax
crate notes.

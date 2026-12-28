# Upstream pins

Manja reuses source from Zed where doing so saves work and the GPL license is
acceptable for the combined work. All adapted source keeps its GPL notice and
records the upstream revision here.

| Project | Revision | License | Use |
|---|---|---|---|
| Zed | `d86112499f2eb84b38d7641587cae3d9a2126b10` | GPL-3.0-or-later for adapted editor/syntax crates | Syntax extraction, rope/text foundations, language data and query assets |
| GPUI | `65540dc32469966a7504550f8c730b05b355ec56` (or the matching published crate version) | Apache-2.0 | Application and window framework |
| tree-sitter | Exact versions locked in `Cargo.lock` | MIT | Parsing and highlight queries |

## Rules

1. Upstream revisions are pinned. No build fetches floating `main`.
2. Adapted source lives in explicit crates under `crates/` with a local
   `UPSTREAM.md` naming the source files and revision.
3. Modifications to adapted source stay in reviewable patches or clearly
   separated modules.
4. Vendored query files keep provenance and their upstream license notices.
5. New first-party source is GPL-3.0-or-later and follows the workspace style.

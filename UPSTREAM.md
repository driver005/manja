# Upstream pins

Manja is a native Rust editor built from independent, permissively licensed
crates. No upstream editor source is copied into this repository.

| Project / crate | Version or revision | License | Use |
|---|---|---|---|
| `gpui`, `gpui_platform` | crates.io `=0.3.0` (published from GPUI commit `531fd5df2f7fb9c6f8406f885c5254dfa5755ba9`) | Apache-2.0 | Window, input, text rendering, application/UI framework |
| `floem-editor-core` | crates.io `=0.3.0` | MIT | Text buffer, cursors, selections, modes, motions, commands behind the editor layer |
| `floem_rope` | crates.io `0.3.0`, brought in by `floem-editor-core` | Apache-2.0 | Rope used by the editor core |
| `strum` | crates.io `=0.28.0` | MIT | Enum string/parse derives in `runtime`, `app`, and `editor` |
| `tree-sitter`, `tree-sitter-highlight` | Exact versions locked in `Cargo.lock` | MIT | Parsing, queries, highlighting |
| Language grammars and queries | Versions/commits recorded in each `plugins/langs/<language>/UPSTREAM.md` | MIT/Apache-2.0/etc. as recorded | Per-language C ABI plugin crates |
| `clap` | crates.io `=4.6.7` | MIT OR Apache-2.0 | Command-line parsing in `app` and `wrapper`; not linked into plugins |
| `serde`, `toml` | crates.io exact versions locked in `Cargo.lock` (`serde =1.0.230`, `toml =1.2.3`) | MIT OR Apache-2.0 | Schema parsing in `wrapper` and `plugin.toml` manifest parsing in `runtime`; not linked into `abi`, app, or plugins |

## Rules

1. Pin exact versions. Versions are locked in `Cargo.lock`.
2. Depend on published crates. Use a pinned git revision only when no usable
   published crate exists, and record the revision here first.
3. Keep upstream editor-core types behind `editor`; keep GPUI types out of
   the editor and syntax crates.
4. Do not copy Zed editor/syntax source or Zed extension infrastructure. The
   previous C++ prototype and earlier Zed-source exploration are historical and
   not dependencies.
5. Query assets and grammar files keep their upstream notices and provenance in
their owning `plugins/langs/<language>` plugin crate.
6. ABI source of truth is `abi/plugin.v1.toml`; run `wrapper generate` and
   commit the resulting `include/manja/plugin.h` and `crates/abi` outputs.

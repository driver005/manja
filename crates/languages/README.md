# languages

FFI plugin descriptors and bundled query assets for Manja's built-in languages.

Each language is a plugin descriptor (`ManjaPluginDescriptorV1`) with plugin ID
`language.<id>` and an activation callback that registers that plugin's static
`ManjaLanguageDescriptorV1` through `ManjaHostApiV1::register_language`.
Descriptors point only at immutable static strings, arrays, and query assets,
so host copies remain valid for the process lifetime. Descriptor
`get_grammar` callbacks return the official `TSLanguage*` pointer from the
pinned tree-sitter grammar crate, with grammar ABI version 15.

Rust consumers iterate `BuiltinLanguagePlugins::descriptors()` to activate the
built-ins or call its lookup helpers (`find_plugin`, `find_language`,
`detect_path`). `BuiltinLanguageRegistry` is an owned map index over the same
static descriptors. Query provenance remains available through `QuerySet` and
`BuiltinLanguagePlugins::query_sources(id)`.

## Hidden language

`markdown_inline` is an injection-only language. It still has a plugin and a
language descriptor so the host can resolve it by ID for injections, but its
descriptor has no extensions or filenames and it is excluded from
`BuiltinLanguagePlugins::user_languages()` / listed in `hidden_language_ids()`.
The C ABI descriptor has no hidden flag; the runtime should index detection
only by descriptor extensions/filenames and keep hidden IDs out of user-facing
language pickers.

## Gates

```sh
cargo fmt --all --check
cargo clippy -p languages --all-targets -- -D warnings
cargo test -p languages
```

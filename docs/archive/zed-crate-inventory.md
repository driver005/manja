# Historical Zed crate inventory

This inventory was prepared for an abandoned Zed-source extraction. The
current stack does not use Zed source; see `UPSTREAM.md` and
`docs/architecture.md`.

Zed main was inspected at `d86112499f2eb84b38d7641587cae3d9a2126b10` (241
crates).

- **Reuse directly:** 5 Zed-tree crates with Apache-2.0 licenses.
- **Fork/adapt now:** 7 crates or source areas, GPL-3.0-or-later.
- **Fork later:** 2 crates, deferred until multi-file views.
- **Skip for this implementation window:** 227 crates.

The application license is GPL-3.0-or-later. Adapted Zed source keeps its
upstream notices and is tracked in per-crate `UPSTREAM.md` files.

## Reuse directly (Apache-2.0)

`collections`, `gpui_tokio`, `path`, `util`, `util_macros`

Also reused from outside the Zed tree:

- Official GPUI repository: `gpui`, `gpui_platform`, `gpui_shared_string`,
  `gpui_util`, `sum_tree`, `gpui_scheduler`, `refineable`, `gpui_http_client`.
- `gpui-component` if a generic control is worth adding.
- `tree-sitter`, `tree-sitter-highlight`, and official grammar crates.
- Ordinary Cargo dependencies that do not bring a second editor framework.

## Fork/adapt now (GPL-3.0-or-later)

| Source | Reused portion | Left behind |
|---|---|---|
| `language_core` | Grammar/query configuration, highlight cache and map, language config, query helpers, code labels | LSP adapter traits, extension manifest plumbing, toolchain support |
| `language` | Syntax map, injection layers, parse scheduling, highlight iteration, selected buffer parsing | LSP, RPC, project/workspace integration, extension hooks |
| `grammars` | Query assets, grammar registration and query metadata | Extension-driven installation |
| `languages` | Built-in language metadata and query references | LSP adapters, toolchain resolvers, project/modeline hooks |
| `rope` | Rope and incremental text storage | Editor service dependencies |
| `text` | Snapshots, patches, anchors, versioned text operations | UI/editor-specific layers |
| `syntax_theme` | Highlight-ID-to-style mapping if it survives the adapter cut | Zed settings/theme registry coupling |

## Fork later

| Source | When |
|---|---|
| `multi_buffer` | Multi-file excerpts after the single-buffer editor is stable |
| `buffer_diff` | Alongside multi-buffer or later diff/merge work |

## Skip for Phases 0–3

### Editor, workspace, and UI chrome

`activity_indicator`, `breadcrumbs`, `command_palette`, `command_palette_hooks`, `component`, `component_preview`, `diagnostics`, `editor`, `editor_benchmarks`, `encoding_selector`, `file_finder`, `file_icons`, `go_to_line`, `input_latency_ui`, `keymap_editor`, `line_ending_selector`, `menu`, `notifications`, `open_path_prompt`, `outline`, `outline_panel`, `picker`, `picker_preview`, `platform_title_bar`, `project`, `project_benchmarks`, `project_bookmarks`, `project_panel`, `project_symbols`, `recent_projects`, `screen_capture`, `search`, `sidebar`, `snippet`, `snippet_provider`, `snippets_ui`, `tab_switcher`, `tasks_ui`, `terminal`, `terminal_view`, `title_bar`, `ui`, `ui_input`, `ui_macros`, `ui_prompt`, `vim`, `vim_mode_setting`, `which_key`, `workspace`, `worktree`, `worktree_benchmarks`, `zed_actions`

### Extension/plugin system

`extension`, `extension_api`, `extension_cli`, `extension_host`, `extension_suggest`, `extensions_ui`, `language_extension`, `theme_extension`, `debug_adapter_extension`

### LSP, language services, toolchains

`lsp`, `language_tools`, `language_selector`, `language_onboarding`, `language_detection`, `lsp_command_selector`, `lsp_locations`, `toolchain_selector`, `prettier`, `node_runtime`, `json_schema_store`, `shell_command_parser`, `docs_preprocessor`, `call_hierarchy`

### AI, agents, language models, edit prediction

`acp_thread`, `acp_tools`, `agent`, `agent_servers`, `agent_settings`, `agent_skills`, `agent_ui`, `agent_ui_benchmarks`, `ai_onboarding`, `anthropic`, `bedrock`, `codestral`, `context_server`, `copilot`, `copilot_chat`, `copilot_ui`, `deepseek`, `edit_prediction`, `edit_prediction_cli`, `edit_prediction_context`, `edit_prediction_metrics`, `edit_prediction_types`, `edit_prediction_ui`, `google_ai`, `language_model`, `language_model_core`, `language_model_selector`, `language_models`, `language_models_cloud`, `llama_cpp`, `lmstudio`, `mistral`, `ollama`, `open_ai`, `open_router`, `openai_subscribed`, `opencode`, `prompt_store`, `x_ai`, `x_ai_subscribed`, `zeta_prompt`, `web_search`, `web_search_providers`, `eval_cli`, `eval_utils`

### Collaboration, cloud, networking, telemetry

`aws_http_client`, `call`, `channel`, `client`, `cloud_api_client`, `cloud_api_types`, `cloud_llm_client`, `collab`, `collab_ui`, `credentials_provider`, `feedback`, `github_releases`, `http_client_tls`, `http_proxy`, `livekit_api`, `livekit_client`, `net`, `oauth_callback_server`, `proto`, `proxy_handshake`, `remote`, `remote_connection`, `remote_server`, `reqwest_client`, `rpc`, `release_channel`, `telemetry`, `telemetry_events`, `hang_telemetry`, `zed_credentials_provider`, `feature_flags`, `feature_flags_macros`, `askpass`

### Content tools, VCS, debug, preview, search helpers

`streaming_diff`, `dap`, `dap_adapters`, `debugger_tools`, `debugger_ui`, `git`, `git_hosting_providers`, `git_ui`, `git_ui_core`, `markdown`, `markdown_preview`, `mermaid_render`, `html_to_markdown`, `image_viewer`, `svg_preview`, `tabular_data_preview`, `task`, `audio`, `repl`, `zlog`, `zlog_settings`, `ztracing`, `ztracing_macro`, `time_format`, `explorer_command`, `fuzzy`, `fuzzy_nucleo`

### App platform, settings, themes, storage, build support

`action_log`, `assets`, `auto_update`, `auto_update_helper`, `auto_update_ui`, `benchmarks`, `cli`, `clock`, `crashes`, `db`, `dev_container`, `env_var`, `etw_tracing`, `file_content`, `fs`, `fs_benchmarks`, `icons`, `install_cli`, `inspector_ui`, `journal`, `managed_resources`, `migrator`, `miniprofiler_ui`, `onboarding`, `paths`, `sandbox`, `sandbox_linux`, `sandbox_linux_test`, `schema_generator`, `session`, `settings`, `settings_content`, `settings_json`, `settings_macros`, `settings_profile_selector`, `settings_ui`, `sqlez`, `sqlez_macros`, `system_specs`, `theme`, `theme_importer`, `theme_selector`, `theme_settings`, `watch`, `windows_resources`, `zed`, `zed_env_vars`

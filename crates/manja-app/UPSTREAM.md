# manja-app upstream

`crates/manja-app` is first-party Manja source licensed GPL-3.0-or-later. It
uses the official GPUI crates (Apache-2.0) as external dependencies; no GPUI
source is vendored here.

## GPUI dependencies

| Crate | Source | Exact version | License |
|---|---|---|---|
| `gpui` | crates.io, official `zed-industries/gpui` repository | `=0.3.0` | Apache-2.0 |
| `gpui_platform` | crates.io, official `zed-industries/gpui` repository | `=0.3.0` | Apache-2.0 |

Both crates come from the same published official GPUI release. Their
`.cargo_vcs_info.json` records upstream commit
`531fd5df2f7fb9c6f8406f885c5254dfa5755ba9` (repository
`https://github.com/zed-industries/gpui`). The workspace pin in the root
`UPSTREAM.md` is `65540dc32469966a7504550f8c730b05b355ec56`; the published
`0.3.0` crates were selected because they are the official release available
from crates.io and build cleanly on this host.

Transitive crates (including `gpui_platform_linux`, `gpui_renderer_wgpu`,
`wgpu`, `cosmic-text`, `x11rb`, and `calloop`) are locked to exact versions in
the workspace `Cargo.lock`.

Features enabled:

- `gpui`: `default-features = false`, `features = ["x11"]`
- `gpui_platform`: `features = ["x11"]` (Linux X11 backend, works under Xvfb;
  Wayland is not enabled)

Zed editor/workspace/application crates and GPUI-Kit-C++ are not used.

## API notes

GPUI 0.3 uses the `gpui_platform::application()` builder with
`Application::with_quit_mode(QuitMode::LastWindowClosed)`, `App::open_window`
returning a `Task<anyhow::Result<WindowHandle<_>>>`, and `Render` views with
`&mut Window` and `&mut Context<Self>`. Window title is set through
`WindowOptions::titlebar: Some(TitlebarOptions { title: ... })`, and window
lifecycle is observed through `App::on_window_closed`. The shell code documents
the concrete entry shape in `src/shell.rs`.

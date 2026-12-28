//! GPUI shell view and window setup for Manja.
//!
//! The shell owns the official-GPUI window, focus handling, keybindings, and
//! the empty editor-like surface. Commands are routed through
//! [`crate::commands::ShellCommand`] so future `manja-editor` / `manja-syntax`
//! integration only needs to extend the command seam and replace the
//! placeholder body inside [`Shell::render`].
//!
//! GPUI 0.3 API shape (verified against the published `gpui` 0.3.0 examples):
//! - Entry point: `gpui_platform::application().run(|cx: &mut App| { ... })`.
//! - Window creation: `cx.open_window(WindowOptions { window_bounds,
//!   titlebar: Some(TitlebarOptions { title: Some("Manja".into()), .. }),
//!   ..Default::default() }, |window, cx| cx.new(|cx| Shell::new(window, cx)))`.
//! - The closure returns `Task<anyhow::Result<WindowHandle<Shell>>>`; the app
//!   spawns a task to await it and logs/propagates failures.
//! - Views implement `Render::render(&mut self, &mut Window, &mut Context<Self>)`.
//! - Actions use the `actions!` macro and are bound with `App::bind_keys`.

use gpui::{
    App, Bounds, Context, FocusHandle, KeyBinding, Render, SharedString, TitlebarOptions, Window,
    WindowBounds, WindowOptions, actions, div, prelude::*, px, rgb, size,
};

use crate::commands::{ShellCommand, ShellEffect, ShellModel};

actions!(
    manja,
    [
        Quit,
        CloseWindow,
        NewDocument,
        OpenDocument,
        SaveDocument,
        ToggleCommandPalette,
        Boom
    ]
);

/// Default window dimensions in logical pixels.
pub const DEFAULT_WINDOW_SIZE: (f32, f32) = (1200.0, 800.0);
/// Minimum window dimensions in logical pixels.
pub const MINIMUM_WINDOW_SIZE: (f32, f32) = (640.0, 480.0);

const COLOR_EDITOR_BG: u32 = 0x1e1e1e;
const COLOR_PANEL_BG: u32 = 0x252526;
const COLOR_GUTTER_BG: u32 = 0x1b1b1b;
const COLOR_STATUS_BG: u32 = 0x007acc;
const COLOR_BORDER: u32 = 0x333333;
const COLOR_TEXT: u32 = 0xd4d4d4;
const COLOR_MUTED: u32 = 0x858585;

/// Bind the shell keybindings. Escape and Ctrl/Cmd+Q quit; Ctrl/Cmd+W closes
/// the active window. Remaining bindings exercise the command seam.
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("escape", Quit, None),
        KeyBinding::new("ctrl-q", Quit, None),
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("ctrl-w", CloseWindow, None),
        KeyBinding::new("cmd-w", CloseWindow, None),
        KeyBinding::new("ctrl-n", NewDocument, None),
        KeyBinding::new("cmd-n", NewDocument, None),
        KeyBinding::new("ctrl-o", OpenDocument, None),
        KeyBinding::new("cmd-o", OpenDocument, None),
        KeyBinding::new("ctrl-s", SaveDocument, None),
        KeyBinding::new("cmd-s", SaveDocument, None),
        KeyBinding::new("ctrl-shift-p", ToggleCommandPalette, None),
        KeyBinding::new("cmd-shift-p", ToggleCommandPalette, None),
    ]);
}

/// Build the main window options: centered, 1200x800, titled "Manja".
pub fn window_options(cx: &App) -> WindowOptions {
    let bounds = Bounds::centered(
        None,
        size(px(DEFAULT_WINDOW_SIZE.0), px(DEFAULT_WINDOW_SIZE.1)),
        cx,
    );
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(MINIMUM_WINDOW_SIZE.0), px(MINIMUM_WINDOW_SIZE.1))),
        titlebar: Some(TitlebarOptions {
            title: Some(SharedString::from("Manja")),
            ..Default::default()
        }),
        app_id: Some(String::from("manja")),
        ..Default::default()
    }
}

/// Root application view.
pub struct Shell {
    model: ShellModel,
    focus_handle: FocusHandle,
}

impl Shell {
    /// Create the shell view and move keyboard focus to it.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        Self {
            model: ShellModel::new(),
            focus_handle,
        }
    }

    /// Run one command through the pure model and apply its effect.
    ///
    /// This is the single dispatch point for keyboard actions and the smoke
    /// test. Future editor commands should extend [`ShellCommand`],
    /// [`ShellEffect`], and this match rather than adding parallel paths.
    pub fn dispatch(&mut self, command: ShellCommand, window: &mut Window, cx: &mut Context<Self>) {
        let effect = self.model.apply(command);
        cx.notify();
        match effect {
            ShellEffect::None => {}
            ShellEffect::CloseWindow => window.remove_window(),
            ShellEffect::Quit => {
                window.remove_window();
                cx.quit();
            }
        }
    }

    fn render_header(&self) -> impl IntoElement {
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .h(px(36.0))
            .px_4()
            .bg(rgb(COLOR_PANEL_BG))
            .border_b_1()
            .border_color(rgb(COLOR_BORDER))
            .child(div().text_base().child("Manja"))
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(COLOR_MUTED))
                    .child("untitled"),
            )
    }

    fn render_editor_surface(&self) -> impl IntoElement {
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .child(
                // Empty line-number gutter placeholder.
                div()
                    .flex_none()
                    .w(px(56.0))
                    .h_full()
                    .pr_3()
                    .bg(rgb(COLOR_GUTTER_BG))
                    .border_r_1()
                    .border_color(rgb(COLOR_BORDER))
                    .text_right()
                    .text_color(rgb(COLOR_MUTED))
                    .child("1"),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .gap_2()
                    .p_4()
                    .child(
                        div()
                            .text_base()
                            .text_color(rgb(COLOR_MUTED))
                            .child("Empty buffer"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(COLOR_MUTED))
                            .child("Editor surface placeholder. Escape or Ctrl+Q quits."),
                    )
                    .when(self.model.palette_visible(), |element| {
                        element.child(
                            div()
                                .mt_4()
                                .p_3()
                                .border_1()
                                .border_color(rgb(COLOR_BORDER))
                                .bg(rgb(COLOR_PANEL_BG))
                                .text_color(rgb(COLOR_TEXT))
                                .child("Command palette placeholder"),
                        )
                    }),
            )
    }

    fn render_status_bar(&self) -> impl IntoElement {
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .h(px(24.0))
            .px_3()
            .bg(rgb(COLOR_STATUS_BG))
            .text_sm()
            .child(self.model.status().to_owned())
            .child(format!(
                "Ln 1, Col 1  UTF-8  Commands: {}",
                self.model.command_count()
            ))
    }
}

impl Render for Shell {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .key_context("ManjaShell")
            .track_focus(&self.focus_handle)
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(COLOR_EDITOR_BG))
            .text_color(rgb(COLOR_TEXT))
            .text_sm()
            .on_action(cx.listener(|this, _: &Quit, window, cx| {
                this.dispatch(ShellCommand::Quit, window, cx);
            }))
            .on_action(cx.listener(|this, _: &CloseWindow, window, cx| {
                this.dispatch(ShellCommand::CloseWindow, window, cx);
            }))
            .on_action(cx.listener(|this, _: &NewDocument, window, cx| {
                this.dispatch(ShellCommand::NewDocument, window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenDocument, window, cx| {
                this.dispatch(ShellCommand::OpenDocument, window, cx);
            }))
            .on_action(cx.listener(|this, _: &SaveDocument, window, cx| {
                this.dispatch(ShellCommand::SaveDocument, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleCommandPalette, window, cx| {
                this.dispatch(ShellCommand::ToggleCommandPalette, window, cx);
            }))
            .on_action(cx.listener(|this, _: &Boom, window, cx| {
                this.dispatch(ShellCommand::Boom, window, cx);
            }))
            .child(self.render_header())
            .child(self.render_editor_surface())
            .child(self.render_status_bar())
    }
}

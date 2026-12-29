//! Application startup and deterministic smoke-run scheduling.

use std::{cell::RefCell, path::PathBuf, rc::Rc};

use editor::Editor;
use gpui::{App, AppContext, QuitMode, Window};
use gpui_platform::application;

use crate::{
    shell::{self, Shell},
    smoke::{SmokeConfig, SmokeTrigger},
};

/// Runs the Manja window with the loaded editor document and plugin directory.
///
/// With `smoke == None` this runs the normal interactive event loop. With a
/// [`SmokeConfig`] the window opens, waits for the requested number of painted
/// frames, triggers the configured exit path, and returns cleanly.
pub fn run(smoke: Option<SmokeConfig>, editor: Editor, plugin_dir: PathBuf) -> Result<(), String> {
    let startup_error: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
    let error_slot = Rc::clone(&startup_error);

    application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx: &mut App| {
            shell::bind_keys(cx);
            cx.on_window_closed(|cx, _window_id| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();

            let options = shell::window_options(cx);
            let opening = cx.open_window(options, move |window, cx| {
                if let Some(smoke) = smoke {
                    schedule_smoke(window, smoke);
                }
                cx.new(|cx| Shell::new(window, cx, editor, plugin_dir))
            });

            cx.spawn(async move |cx| {
                if let Err(error) = opening.await {
                    eprintln!("manja: failed to open window: {error:#}");
                    *error_slot.borrow_mut() = Some(format!("failed to open window: {error:#}"));
                    cx.update(|cx| cx.quit());
                }
            })
            .detach();

            cx.activate(true);
        });

    match startup_error.borrow_mut().take() {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

/// Schedule the smoke run to exit after `smoke.frames` rendered frames.
fn schedule_smoke(window: &mut Window, smoke: SmokeConfig) {
    schedule_smoke_frame(window, smoke, 1);
}

fn schedule_smoke_frame(window: &mut Window, smoke: SmokeConfig, frame: usize) {
    window.on_next_frame(move |window, cx| {
        if frame < smoke.frames {
            schedule_smoke_frame(window, smoke, frame + 1);
            return;
        }

        match smoke.trigger {
            SmokeTrigger::Frames => {
                println!(
                    "manja-smoke: reached {} painted frames; closing window",
                    smoke.frames
                );
                close_and_quit(window, cx);
            }
            SmokeTrigger::Close => {
                println!(
                    "manja-smoke: reached {} painted frames; simulating window close",
                    smoke.frames
                );
                close_and_quit(window, cx);
            }
            SmokeTrigger::Escape => {
                println!(
                    "manja-smoke: reached {} painted frames; dispatching Quit action (Escape smoke path)",
                    smoke.frames
                );
                window.dispatch_action(Box::new(shell::Quit), cx);
            }
            SmokeTrigger::Boom => {
                println!(
                    "manja-smoke: reached {} painted frames; dispatching boom command",
                    smoke.frames
                );
                window.dispatch_action(Box::new(shell::Boom), cx);
            }
        }
    });
}

fn close_and_quit(window: &mut Window, cx: &mut App) {
    window.remove_window();
    cx.quit();
}

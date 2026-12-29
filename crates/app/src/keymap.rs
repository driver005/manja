//! Pure key-to-command translation for the single-document editor view.
//!
//! The keymap is a small, explicit table keyed by mode and a normalized chord
//! string (`ctrl`, `alt`, `shift` are canonical; GPUI's `platform`/command
//! modifier normalizes to `ctrl`). Editor operations map to
//! `editor::Command` wherever the editor API covers them. This is not the
//! future LazyVim layer; it is the minimal modal seam for the current slice.

use editor::{Command, Mode};

use crate::consts::DEFAULT_KEYMAP;

mod command;
mod input;
mod mode;

pub use crate::types::{BindingSpec, KeyBehavior, KeyModifiers};
pub use command::AppCommand;
pub use input::KeyInput;
pub use mode::BindingMode;

#[cfg(test)]
#[path = "../tests/keymap.rs"]
mod tests;

/// Table-driven key-to-command translator over an explicit binding table.
pub struct Keymap;

impl Keymap {
    /// Creates the stateless key translator.
    #[allow(dead_code)]
    pub const fn new() -> Self {
        Self
    }

    /// Drops the stateless key translator.
    #[allow(dead_code)]
    pub const fn destroy(self) {
        let _ = self;
    }

    /// Translate a key press in `mode` through the default keymap table.
    pub fn map(mode: Mode, input: &KeyInput) -> Option<AppCommand> {
        Self::map_with(mode, input, DEFAULT_KEYMAP)
    }

    /// Translate a key press through an explicit keymap table.
    pub fn map_with(mode: Mode, input: &KeyInput, bindings: &[BindingSpec]) -> Option<AppCommand> {
        let chord = input.chord();
        if let Some(spec) = bindings
            .iter()
            .find(|spec| spec.chord == chord && spec.mode.matches(mode))
        {
            return Self::resolve_behavior(mode, input, spec.behavior);
        }

        if mode.is_insert() {
            return input
                .plain_text()
                .map(|text| AppCommand::Editor(Command::InsertText(text)));
        }
        None
    }

    fn resolve_behavior(mode: Mode, input: &KeyInput, behavior: KeyBehavior) -> Option<AppCommand> {
        let command = match behavior {
            KeyBehavior::Escape => {
                if mode.is_normal() {
                    return None;
                }
                Command::EnterMode(Mode::Normal)
            }
            KeyBehavior::InsertNewline => Command::InsertNewline,
            KeyBehavior::InsertTab => Command::InsertTab,
            KeyBehavior::Backspace => Command::Backspace,
            KeyBehavior::DeleteForward => Command::DeleteForward,
            KeyBehavior::DeleteSelection => Command::DeleteSelection,
            KeyBehavior::DeleteUnderCursor => Command::Backspace,
            KeyBehavior::Move(motion) => Command::Move {
                motion,
                count: 1,
                extend: mode.is_visual() || input.modifiers.shift,
            },
            KeyBehavior::InsertAtCursor => Command::EnterMode(Mode::Insert),
            KeyBehavior::EnterVisual(kind) => Command::EnterMode(Mode::Visual(kind)),
            KeyBehavior::Undo => Command::Undo,
            KeyBehavior::Redo => Command::Redo,
            KeyBehavior::SelectAll => Command::SelectAll,
            KeyBehavior::AppendAfterCursor => return Some(AppCommand::AppendAfterCursor),
            KeyBehavior::Save => return Some(AppCommand::Save),
            KeyBehavior::Paste => return Some(AppCommand::Paste),
            KeyBehavior::Copy => return Some(AppCommand::Copy),
            KeyBehavior::Cut => return Some(AppCommand::Cut),
            KeyBehavior::ScrollPage(direction) => return Some(AppCommand::ScrollPage(direction)),
        };
        Some(AppCommand::Editor(command))
    }
}

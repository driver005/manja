//! Pure single-line prompt state and key translation for keyboard workflows.
//!
//! Find, save-as, and open prompts share one editable line buffer. This module
//! contains no GPUI types so buffer editing, key mapping, display formatting,
//! and path parsing are unit-testable without a window.

use std::path::PathBuf;

use crate::keymap::KeyInput;

mod buffer;
mod kind;

pub use crate::types::PromptKeyEvent;
pub use buffer::PromptBuffer;
pub use kind::PromptKind;

#[cfg(test)]
#[path = "../tests/prompt.rs"]
mod tests;

/// Translates a normalized key press into a prompt action.
///
/// Prompt handling takes precedence over the editor keymap while a prompt is
/// active, so Escape always cancels the prompt rather than leaving a modal
/// editor mode.
pub fn map_prompt_key(input: &KeyInput) -> PromptKeyEvent {
    let key = input.key.to_ascii_lowercase();
    let ctrl = input.modifiers.control || input.modifiers.platform;
    if key == "escape" {
        return PromptKeyEvent::Cancel;
    }
    if ctrl && key == "v" {
        return PromptKeyEvent::PasteRequested;
    }
    if input.modifiers.alt && !ctrl && key == "c" {
        return PromptKeyEvent::ToggleCase;
    }
    if key == "enter" || key == "return" {
        return PromptKeyEvent::Submit {
            reverse: input.modifiers.shift,
        };
    }
    if !ctrl && !input.modifiers.alt {
        match key.as_str() {
            "backspace" => return PromptKeyEvent::Backspace,
            "delete" => return PromptKeyEvent::DeleteForward,
            "left" => return PromptKeyEvent::MoveLeft,
            "right" => return PromptKeyEvent::MoveRight,
            "home" => return PromptKeyEvent::MoveHome,
            "end" => return PromptKeyEvent::MoveEnd,
            _ => {}
        }
    }
    if let Some(text) = input.plain_text() {
        return PromptKeyEvent::Insert(text);
    }
    PromptKeyEvent::Ignore
}

/// Applies a non-clipboard prompt key action to `buffer`.
///
/// Returns `true` when the buffer changed. Submit, Cancel, ToggleCase, and
/// PasteRequested are the shell's responsibility and return `false` here.
pub fn apply_buffer_key(buffer: &mut PromptBuffer, event: &PromptKeyEvent) -> bool {
    match event {
        PromptKeyEvent::Insert(text) => buffer.insert(text),
        PromptKeyEvent::Backspace => buffer.backspace(),
        PromptKeyEvent::DeleteForward => buffer.delete_forward(),
        PromptKeyEvent::MoveLeft => buffer.move_left(),
        PromptKeyEvent::MoveRight => buffer.move_right(),
        PromptKeyEvent::MoveHome => buffer.move_home(),
        PromptKeyEvent::MoveEnd => buffer.move_end(),
        PromptKeyEvent::PasteRequested
        | PromptKeyEvent::Submit { .. }
        | PromptKeyEvent::Cancel
        | PromptKeyEvent::ToggleCase
        | PromptKeyEvent::Ignore => false,
    }
}

/// Parses a non-empty path prompt value, trimming surrounding whitespace.
pub fn parse_path(input: &str) -> Option<PathBuf> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(PathBuf::from(trimmed))
    }
}

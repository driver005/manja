//! Crate-level constants for the Manja desktop app.

use editor::{Motion, VisualMode};

use crate::keymap::{BindingMode, BindingSpec, KeyBehavior};

/// Default number of recent versions retained per document.
pub(crate) const DEFAULT_MAX_VERSIONS_PER_DOCUMENT: usize = 8;
/// Plugin identifier of the app-owned document service plugin.
pub(crate) const DOCUMENT_PLUGIN_ID: &str = "document.app";
/// Monospace font family for editor and gutter text.
pub(crate) const EDITOR_FONT_FAMILY: &str = "monospace";
/// Editor font size in logical pixels.
pub(crate) const FONT_SIZE: f32 = 14.0;
/// Height of one logical line in logical pixels.
pub(crate) const LINE_HEIGHT: f32 = 20.0;
/// Fixed line-number gutter width in logical pixels.
pub(crate) const GUTTER_WIDTH: f32 = 56.0;
/// Left padding between the gutter separator and text.
pub(crate) const TEXT_PADDING: f32 = 8.0;
pub(crate) const COLOR_BG: u32 = 0x1e1e1e;
pub(crate) const COLOR_GUTTER_BG: u32 = 0x1b1b1b;
pub(crate) const COLOR_BORDER: u32 = 0x333333;
pub(crate) const COLOR_TEXT: u32 = 0xd4d4d4;
pub(crate) const COLOR_MUTED: u32 = 0x858585;
pub(crate) const COLOR_CURRENT_LINE: u32 = 0x2a2d2e;
pub(crate) const COLOR_SELECTION: u32 = 0x264f78;
pub(crate) const COLOR_SEARCH_MATCH: u32 = 0x5a4a1f;
pub(crate) const COLOR_CARET: u32 = 0xaeafad;
pub(crate) const COLOR_CARET_UNFOCUSED: u32 = 0x5a5a5a;
/// Default window dimensions in logical pixels.
pub(crate) const DEFAULT_WINDOW_SIZE: (f32, f32) = (1200.0, 800.0);
/// Minimum window dimensions in logical pixels.
pub(crate) const MINIMUM_WINDOW_SIZE: (f32, f32) = (640.0, 480.0);
/// Header height in logical pixels.
pub(crate) const HEADER_HEIGHT: f32 = 36.0;
/// Status bar height in logical pixels.
pub(crate) const STATUS_HEIGHT: f32 = 24.0;
/// Prompt bar height in logical pixels.
pub(crate) const PROMPT_HEIGHT: f32 = 28.0;
pub(crate) const COLOR_EDITOR_BG: u32 = 0x1e1e1e;
pub(crate) const COLOR_PANEL_BG: u32 = 0x252526;
pub(crate) const COLOR_PROMPT_BG: u32 = 0x2d2d30;
pub(crate) const COLOR_STATUS_BG: u32 = 0x007acc;
/// Number of extra logical lines requested around the visible window.
pub(crate) const OVERSCAN_LINES: usize = 2;
/// Maximum accepted frame count, keeping smoke runs bounded.
pub(crate) const MAX_SMOKE_FRAMES: usize = 600;
/// Default frame count when `MANJA_SMOKE_TRIGGER` is set without
/// `MANJA_SMOKE_FRAMES`.
pub(crate) const DEFAULT_SMOKE_FRAMES: usize = 3;

/// Default modal keymap table for the current editor slice.
///
/// Unimplemented by design: counts, operators, `:` commands, `dd`/`yy`, search,
/// text objects, registers, and multi-key sequences.
pub(crate) const DEFAULT_KEYMAP: &[BindingSpec] = &[
    // Shared modal and control bindings.
    BindingSpec {
        mode: BindingMode::Any,
        chord: "escape",
        behavior: KeyBehavior::Escape,
    },
    BindingSpec {
        mode: BindingMode::Any,
        chord: "ctrl-z",
        behavior: KeyBehavior::Undo,
    },
    BindingSpec {
        mode: BindingMode::Any,
        chord: "ctrl-shift-z",
        behavior: KeyBehavior::Redo,
    },
    BindingSpec {
        mode: BindingMode::Any,
        chord: "ctrl-y",
        behavior: KeyBehavior::Redo,
    },
    BindingSpec {
        mode: BindingMode::Any,
        chord: "ctrl-s",
        behavior: KeyBehavior::Save,
    },
    BindingSpec {
        mode: BindingMode::Any,
        chord: "ctrl-a",
        behavior: KeyBehavior::SelectAll,
    },
    BindingSpec {
        mode: BindingMode::Any,
        chord: "ctrl-c",
        behavior: KeyBehavior::Copy,
    },
    BindingSpec {
        mode: BindingMode::Any,
        chord: "ctrl-x",
        behavior: KeyBehavior::Cut,
    },
    BindingSpec {
        mode: BindingMode::Any,
        chord: "pageup",
        behavior: KeyBehavior::ScrollPage(-1),
    },
    BindingSpec {
        mode: BindingMode::Any,
        chord: "pagedown",
        behavior: KeyBehavior::ScrollPage(1),
    },
    // Arrow and Home/End motion in all modes; insert mode only extends with Shift.
    BindingSpec {
        mode: BindingMode::Any,
        chord: "left",
        behavior: KeyBehavior::Move(Motion::Left),
    },
    BindingSpec {
        mode: BindingMode::Any,
        chord: "right",
        behavior: KeyBehavior::Move(Motion::Right),
    },
    BindingSpec {
        mode: BindingMode::Any,
        chord: "up",
        behavior: KeyBehavior::Move(Motion::Up),
    },
    BindingSpec {
        mode: BindingMode::Any,
        chord: "down",
        behavior: KeyBehavior::Move(Motion::Down),
    },
    BindingSpec {
        mode: BindingMode::Any,
        chord: "shift-left",
        behavior: KeyBehavior::Move(Motion::Left),
    },
    BindingSpec {
        mode: BindingMode::Any,
        chord: "shift-right",
        behavior: KeyBehavior::Move(Motion::Right),
    },
    BindingSpec {
        mode: BindingMode::Any,
        chord: "shift-up",
        behavior: KeyBehavior::Move(Motion::Up),
    },
    BindingSpec {
        mode: BindingMode::Any,
        chord: "shift-down",
        behavior: KeyBehavior::Move(Motion::Down),
    },
    BindingSpec {
        mode: BindingMode::Any,
        chord: "home",
        behavior: KeyBehavior::Move(Motion::LineStart),
    },
    BindingSpec {
        mode: BindingMode::Any,
        chord: "end",
        behavior: KeyBehavior::Move(Motion::LineEnd),
    },
    // Insert-mode editing keys.
    BindingSpec {
        mode: BindingMode::Insert,
        chord: "enter",
        behavior: KeyBehavior::InsertNewline,
    },
    BindingSpec {
        mode: BindingMode::Insert,
        chord: "tab",
        behavior: KeyBehavior::InsertTab,
    },
    BindingSpec {
        mode: BindingMode::Insert,
        chord: "backspace",
        behavior: KeyBehavior::Backspace,
    },
    BindingSpec {
        mode: BindingMode::Insert,
        chord: "delete",
        behavior: KeyBehavior::DeleteForward,
    },
    BindingSpec {
        mode: BindingMode::Insert,
        chord: "ctrl-v",
        behavior: KeyBehavior::Paste,
    },
    // Normal-mode modal navigation and editing.
    BindingSpec {
        mode: BindingMode::Normal,
        chord: "h",
        behavior: KeyBehavior::Move(Motion::Left),
    },
    BindingSpec {
        mode: BindingMode::Normal,
        chord: "j",
        behavior: KeyBehavior::Move(Motion::Down),
    },
    BindingSpec {
        mode: BindingMode::Normal,
        chord: "k",
        behavior: KeyBehavior::Move(Motion::Up),
    },
    BindingSpec {
        mode: BindingMode::Normal,
        chord: "l",
        behavior: KeyBehavior::Move(Motion::Right),
    },
    BindingSpec {
        mode: BindingMode::Normal,
        chord: "0",
        behavior: KeyBehavior::Move(Motion::LineStart),
    },
    BindingSpec {
        mode: BindingMode::Normal,
        chord: "$",
        behavior: KeyBehavior::Move(Motion::LineEnd),
    },
    BindingSpec {
        mode: BindingMode::Normal,
        chord: "i",
        behavior: KeyBehavior::InsertAtCursor,
    },
    BindingSpec {
        mode: BindingMode::Normal,
        chord: "a",
        behavior: KeyBehavior::AppendAfterCursor,
    },
    BindingSpec {
        mode: BindingMode::Normal,
        chord: "x",
        behavior: KeyBehavior::DeleteUnderCursor,
    },
    BindingSpec {
        mode: BindingMode::Normal,
        chord: "v",
        behavior: KeyBehavior::EnterVisual(VisualMode::Character),
    },
    BindingSpec {
        mode: BindingMode::Normal,
        chord: "shift-v",
        behavior: KeyBehavior::EnterVisual(VisualMode::Linewise),
    },
    BindingSpec {
        mode: BindingMode::Normal,
        chord: "delete",
        behavior: KeyBehavior::DeleteForward,
    },
    BindingSpec {
        mode: BindingMode::Normal,
        chord: "backspace",
        behavior: KeyBehavior::DeleteUnderCursor,
    },
    // Visual-mode bare motions extend; v leaves visual mode like Escape.
    BindingSpec {
        mode: BindingMode::Visual,
        chord: "h",
        behavior: KeyBehavior::Move(Motion::Left),
    },
    BindingSpec {
        mode: BindingMode::Visual,
        chord: "j",
        behavior: KeyBehavior::Move(Motion::Down),
    },
    BindingSpec {
        mode: BindingMode::Visual,
        chord: "k",
        behavior: KeyBehavior::Move(Motion::Up),
    },
    BindingSpec {
        mode: BindingMode::Visual,
        chord: "l",
        behavior: KeyBehavior::Move(Motion::Right),
    },
    BindingSpec {
        mode: BindingMode::Visual,
        chord: "v",
        behavior: KeyBehavior::Escape,
    },
    BindingSpec {
        mode: BindingMode::Visual,
        chord: "x",
        behavior: KeyBehavior::DeleteSelection,
    },
    BindingSpec {
        mode: BindingMode::Visual,
        chord: "delete",
        behavior: KeyBehavior::DeleteSelection,
    },
    BindingSpec {
        mode: BindingMode::Visual,
        chord: "backspace",
        behavior: KeyBehavior::DeleteSelection,
    },
];

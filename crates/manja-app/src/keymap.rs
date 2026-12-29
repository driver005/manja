//! Pure key-to-command translation for the single-document editor view.
//!
//! The keymap is a small, explicit table keyed by mode and a normalized chord
//! string (`ctrl`, `alt`, `shift` are canonical; GPUI's `platform`/command
//! modifier normalizes to `ctrl`). Editor operations map to
//! `manja_editor::Command` wherever the editor API covers them. This is not the
//! future LazyVim layer; it is the minimal modal seam for the current slice.

use manja_editor::{Command, Editor, Mode, Motion, VisualMode};

/// Modifier state captured from a GPUI keystroke, independent of GPUI types.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct KeyModifiers {
    /// Control key.
    pub control: bool,
    /// Command/Windows/Super key.
    pub platform: bool,
    /// Alt/Option key.
    pub alt: bool,
    /// Shift key.
    pub shift: bool,
    /// Function key modifier.
    pub function: bool,
}

/// One key press in a UI-independent shape.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct KeyInput {
    /// Unmodified key name from the platform (for example `h`, `enter`, `left`).
    pub key: String,
    /// Character that could be typed for this press, when the platform supplies one.
    pub key_char: Option<String>,
    /// Modifier state at the press.
    pub modifiers: KeyModifiers,
}

impl KeyInput {
    /// Creates a key input from key, typed character, and modifiers.
    pub fn new(
        key: impl Into<String>,
        key_char: Option<impl Into<String>>,
        modifiers: KeyModifiers,
    ) -> Self {
        Self {
            key: key.into(),
            key_char: key_char.map(Into::into),
            modifiers,
        }
    }

    /// Builds the normalized chord string used by the keymap table.
    ///
    /// Control and platform/command both become the `ctrl` prefix so one table
    /// entry covers Ctrl and Cmd bindings on every platform.
    pub fn chord(&self) -> String {
        let mut chord = String::new();
        if self.modifiers.control || self.modifiers.platform {
            chord.push_str("ctrl-");
        }
        if self.modifiers.alt {
            chord.push_str("alt-");
        }
        if self.modifiers.shift {
            chord.push_str("shift-");
        }
        chord.push_str(&self.key.to_ascii_lowercase());
        chord
    }
}

/// Mode selector for a keymap table entry.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BindingMode {
    /// Applies in every editing mode.
    Any,
    /// Applies in normal mode only.
    Normal,
    /// Applies in insert mode only.
    Insert,
    /// Applies in any visual mode.
    Visual,
}

impl BindingMode {
    fn matches(self, mode: Mode) -> bool {
        match self {
            Self::Any => true,
            Self::Normal => mode.is_normal(),
            Self::Insert => mode.is_insert(),
            Self::Visual => mode.is_visual(),
        }
    }
}

/// Table-driven key behavior before mode-dependent resolution.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KeyBehavior {
    /// Leave insert/visual mode and return to normal mode.
    Escape,
    /// Insert a newline.
    InsertNewline,
    /// Insert a tab through the editor's tab behavior.
    InsertTab,
    /// Backspace in insert mode or delete the character under the cursor in normal mode.
    Backspace,
    /// Delete forward.
    DeleteForward,
    /// Delete the current selection.
    DeleteSelection,
    /// Move the cursor by a motion; visual mode always extends.
    Move(Motion),
    /// Enter insert mode at the cursor.
    InsertAtCursor,
    /// Enter insert mode after the cursor.
    AppendAfterCursor,
    /// Delete the character under the cursor in normal mode.
    DeleteUnderCursor,
    /// Enter visual mode with the given shape.
    EnterVisual(VisualMode),
    /// Undo the last edit group.
    Undo,
    /// Redo the next edit group.
    Redo,
    /// Save the current document through the editor path.
    Save,
    /// Paste clipboard text into the editor.
    Paste,
    /// Copy selected text (or the current line in normal mode).
    Copy,
    /// Cut selected text through `DeleteSelection`.
    Cut,
    /// Select the whole document.
    SelectAll,
    /// Scroll the viewport by roughly one page (`-1` up, `1` down).
    ScrollPage(i32),
}

/// One entry in the configurable keymap table.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BindingSpec {
    /// Editing mode in which the chord applies.
    pub mode: BindingMode,
    /// Normalized chord string, for example `ctrl-shift-z` or `h`.
    pub chord: &'static str,
    /// Behavior dispatched when the chord matches.
    pub behavior: KeyBehavior,
}

/// Default modal keymap table for the current editor slice.
///
/// Unimplemented by design: counts, operators, `:` commands, `dd`/`yy`, search,
/// text objects, registers, and multi-key sequences.
pub const DEFAULT_KEYMAP: &[BindingSpec] = &[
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

/// Host-level action resolved from a key press.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppCommand {
    /// Execute a `manja-editor` command.
    Editor(Command),
    /// Enter insert mode and move after the current cursor position.
    AppendAfterCursor,
    /// Read text from the clipboard and insert it.
    Paste,
    /// Copy selected text, or the current line in normal mode.
    Copy,
    /// Cut selected text.
    Cut,
    /// Save the current document.
    Save,
    /// Scroll the viewport by pages (`-1` up, `1` down).
    ScrollPage(i32),
}

/// Translate a key press in `mode` through the default keymap table.
pub fn map_key(mode: Mode, input: &KeyInput) -> Option<AppCommand> {
    map_key_with(mode, input, DEFAULT_KEYMAP)
}

/// Translate a key press through an explicit keymap table.
pub fn map_key_with(mode: Mode, input: &KeyInput, bindings: &[BindingSpec]) -> Option<AppCommand> {
    let chord = input.chord();
    if let Some(spec) = bindings
        .iter()
        .find(|spec| spec.chord == chord && spec.mode.matches(mode))
    {
        return resolve_behavior(mode, input, spec.behavior);
    }

    if mode.is_insert() {
        return plain_text(input).map(|text| AppCommand::Editor(Command::InsertText(text)));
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

/// Extracts typed text for insert/prompt modes, rejecting control/meta chords.
pub(crate) fn plain_text(input: &KeyInput) -> Option<String> {
    let modifiers = input.modifiers;
    if modifiers.control || modifiers.platform || modifiers.alt || modifiers.function {
        return None;
    }
    if let Some(key_char) = &input.key_char
        && !key_char.is_empty()
        && !key_char.chars().any(char::is_control)
    {
        return Some(key_char.clone());
    }
    if input.key == "space" {
        return Some(String::from(" "));
    }
    let mut chars = input.key.chars();
    let ch = chars.next()?;
    if chars.next().is_some() || ch.is_control() {
        return None;
    }
    if modifiers.shift && ch.is_ascii_lowercase() {
        return Some(ch.to_ascii_uppercase().to_string());
    }
    Some(ch.to_string())
}

/// Applies the editor-owned subset of an [`AppCommand`] to `editor`.
///
/// Returns `false` for host commands (`Paste`, `Save`, `ScrollPage`) that need
/// clipboard, filesystem, or viewport access. Shell and unit tests share this
/// function so keymap transitions exercise the real editor.
pub fn execute_on_editor(editor: &mut Editor, command: &AppCommand) -> bool {
    match command {
        AppCommand::Editor(command) => {
            editor.execute(command.clone());
            true
        }
        AppCommand::AppendAfterCursor => {
            editor.execute(Command::EnterMode(Mode::Insert));
            editor.execute(Command::Move {
                motion: Motion::Right,
                count: 1,
                extend: false,
            });
            true
        }
        AppCommand::Paste
        | AppCommand::Copy
        | AppCommand::Cut
        | AppCommand::Save
        | AppCommand::ScrollPage(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use manja_editor::TextRange;

    fn key(key: &str) -> KeyInput {
        KeyInput::new(key, None::<String>, KeyModifiers::default())
    }

    fn key_char(key: &str, ch: &str) -> KeyInput {
        KeyInput::new(key, Some(ch), KeyModifiers::default())
    }

    fn ctrl(key: &str, shift: bool) -> KeyInput {
        KeyInput::new(
            key,
            None::<String>,
            KeyModifiers {
                control: true,
                shift,
                ..Default::default()
            },
        )
    }

    #[test]
    fn insert_mode_maps_text_newline_tab_and_deletion() {
        assert_eq!(
            map_key(Mode::Insert, &key_char("a", "a")),
            Some(AppCommand::Editor(Command::InsertText("a".into())))
        );
        assert_eq!(
            map_key(Mode::Insert, &key_char("e", "é")),
            Some(AppCommand::Editor(Command::InsertText("é".into())))
        );
        assert_eq!(
            map_key(Mode::Insert, &key_char("1", "!")),
            Some(AppCommand::Editor(Command::InsertText("!".into())))
        );
        assert_eq!(
            map_key(Mode::Insert, &key("enter")),
            Some(AppCommand::Editor(Command::InsertNewline))
        );
        assert_eq!(
            map_key(Mode::Insert, &key("tab")),
            Some(AppCommand::Editor(Command::InsertTab))
        );
        assert_eq!(
            map_key(Mode::Insert, &key("backspace")),
            Some(AppCommand::Editor(Command::Backspace))
        );
        assert_eq!(
            map_key(Mode::Insert, &key("delete")),
            Some(AppCommand::Editor(Command::DeleteForward))
        );
        assert_eq!(map_key(Mode::Insert, &key("f5")), None);
        let mut platform_v = ctrl("v", false);
        platform_v.modifiers.control = false;
        platform_v.modifiers.platform = true;
        assert_eq!(map_key(Mode::Insert, &platform_v), Some(AppCommand::Paste));
    }

    #[test]
    fn escape_leaves_insert_and_visual_but_is_unhandled_in_normal() {
        assert_eq!(
            map_key(Mode::Insert, &key("escape")),
            Some(AppCommand::Editor(Command::EnterMode(Mode::Normal)))
        );
        assert_eq!(
            map_key(Mode::Visual(VisualMode::Character), &key("escape")),
            Some(AppCommand::Editor(Command::EnterMode(Mode::Normal)))
        );
        assert_eq!(map_key(Mode::Normal, &key("escape")), None);
    }

    #[test]
    fn normal_mode_maps_hjkl_i_a_x_and_arrows() {
        for (chord, motion) in [
            ("h", Motion::Left),
            ("j", Motion::Down),
            ("k", Motion::Up),
            ("l", Motion::Right),
            ("left", Motion::Left),
            ("down", Motion::Down),
            ("up", Motion::Up),
            ("right", Motion::Right),
        ] {
            assert_eq!(
                map_key(Mode::Normal, &key(chord)),
                Some(AppCommand::Editor(Command::Move {
                    motion,
                    count: 1,
                    extend: false,
                })),
                "chord {chord}"
            );
        }
        assert_eq!(
            map_key(Mode::Normal, &key("i")),
            Some(AppCommand::Editor(Command::EnterMode(Mode::Insert)))
        );
        assert_eq!(
            map_key(Mode::Normal, &key("a")),
            Some(AppCommand::AppendAfterCursor)
        );
        assert_eq!(
            map_key(Mode::Normal, &key("x")),
            Some(AppCommand::Editor(Command::Backspace))
        );
        assert_eq!(
            map_key(Mode::Normal, &key("v")),
            Some(AppCommand::Editor(Command::EnterMode(Mode::Visual(
                VisualMode::Character
            ))))
        );
        // Normal-mode letters are not typed text.
        assert_eq!(map_key(Mode::Normal, &key_char("z", "z")), None);
    }

    #[test]
    fn undo_redo_save_and_shift_extension() {
        assert_eq!(
            map_key(Mode::Normal, &ctrl("z", false)),
            Some(AppCommand::Editor(Command::Undo))
        );
        assert_eq!(
            map_key(Mode::Normal, &ctrl("z", true)),
            Some(AppCommand::Editor(Command::Redo))
        );
        assert_eq!(
            map_key(Mode::Normal, &ctrl("y", false)),
            Some(AppCommand::Editor(Command::Redo))
        );
        assert_eq!(
            map_key(Mode::Normal, &ctrl("s", false)),
            Some(AppCommand::Save)
        );
        assert_eq!(
            map_key(Mode::Insert, &ctrl("z", false)),
            Some(AppCommand::Editor(Command::Undo))
        );

        let mut shift_right = key("right");
        shift_right.modifiers.shift = true;
        assert_eq!(
            map_key(Mode::Insert, &shift_right),
            Some(AppCommand::Editor(Command::Move {
                motion: Motion::Right,
                count: 1,
                extend: true,
            }))
        );
        assert_eq!(
            map_key(Mode::Visual(VisualMode::Character), &key("j")),
            Some(AppCommand::Editor(Command::Move {
                motion: Motion::Down,
                count: 1,
                extend: true,
            }))
        );
    }

    #[test]
    fn keymap_table_is_configurable() {
        let bindings = [BindingSpec {
            mode: BindingMode::Normal,
            chord: "j",
            behavior: KeyBehavior::ScrollPage(1),
        }];
        assert_eq!(
            map_key_with(Mode::Normal, &key("j"), &bindings),
            Some(AppCommand::ScrollPage(1))
        );
        assert_eq!(map_key_with(Mode::Normal, &key("h"), &bindings), None);
    }

    #[test]
    fn keymap_commands_drive_editor_state_transitions() {
        let mut editor = Editor::new("abc");
        let insert = map_key(Mode::Normal, &key("i")).unwrap();
        assert!(execute_on_editor(&mut editor, &insert));
        assert_eq!(editor.mode(), Mode::Insert);

        let typed = map_key(Mode::Insert, &key_char("z", "é")).unwrap();
        assert!(execute_on_editor(&mut editor, &typed));
        assert_eq!(editor.text(), "éabc");

        let escape = map_key(Mode::Insert, &key("escape")).unwrap();
        assert!(execute_on_editor(&mut editor, &escape));
        assert_eq!(editor.mode(), Mode::Normal);

        // 'x' deletes the character under the cursor in normal mode.
        let delete = map_key(Mode::Normal, &key("x")).unwrap();
        assert!(execute_on_editor(&mut editor, &delete));
        assert_eq!(editor.text(), "abc");

        let undo = map_key(Mode::Normal, &ctrl("z", false)).unwrap();
        assert!(execute_on_editor(&mut editor, &undo));
        assert_eq!(editor.text(), "\u{e9}abc");

        let redo = map_key(Mode::Normal, &ctrl("z", true)).unwrap();
        assert!(execute_on_editor(&mut editor, &redo));
        assert_eq!(editor.text(), "abc");
    }

    #[test]
    fn append_enters_insert_after_cursor_and_visual_selects() {
        let mut editor = Editor::new("ab");
        let append = map_key(Mode::Normal, &key("a")).unwrap();
        assert!(execute_on_editor(&mut editor, &append));
        assert_eq!(editor.mode(), Mode::Insert);
        assert_eq!(editor.cursor_offset(), 1);
        let typed = map_key(Mode::Insert, &key_char("X", "X")).unwrap();
        assert!(execute_on_editor(&mut editor, &typed));
        assert_eq!(editor.text(), "aXb");

        let mut visual = Editor::new("one two");
        let enter_visual = map_key(Mode::Normal, &key("v")).unwrap();
        assert!(execute_on_editor(&mut visual, &enter_visual));
        let extend = map_key(visual.mode(), &key("l")).unwrap();
        assert!(execute_on_editor(&mut visual, &extend));
        assert_eq!(visual.selection().ranges, vec![TextRange::new(0, 2)]);
        let escape = map_key(visual.mode(), &key("escape")).unwrap();
        assert!(execute_on_editor(&mut visual, &escape));
        assert_eq!(visual.mode(), Mode::Normal);
    }
}

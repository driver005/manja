use super::*;
use editor::{Command, Editor, Mode, Motion, TextRange, VisualMode};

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
        Keymap::map(Mode::Insert, &key_char("a", "a")),
        Some(AppCommand::Editor(Command::InsertText("a".into())))
    );
    assert_eq!(
        Keymap::map(Mode::Insert, &key_char("e", "é")),
        Some(AppCommand::Editor(Command::InsertText("é".into())))
    );
    assert_eq!(
        Keymap::map(Mode::Insert, &key_char("1", "!")),
        Some(AppCommand::Editor(Command::InsertText("!".into())))
    );
    assert_eq!(
        Keymap::map(Mode::Insert, &key("enter")),
        Some(AppCommand::Editor(Command::InsertNewline))
    );
    assert_eq!(
        Keymap::map(Mode::Insert, &key("tab")),
        Some(AppCommand::Editor(Command::InsertTab))
    );
    assert_eq!(
        Keymap::map(Mode::Insert, &key("backspace")),
        Some(AppCommand::Editor(Command::Backspace))
    );
    assert_eq!(
        Keymap::map(Mode::Insert, &key("delete")),
        Some(AppCommand::Editor(Command::DeleteForward))
    );
    assert_eq!(Keymap::map(Mode::Insert, &key("f5")), None);
    let mut platform_v = ctrl("v", false);
    platform_v.modifiers.control = false;
    platform_v.modifiers.platform = true;
    assert_eq!(
        Keymap::map(Mode::Insert, &platform_v),
        Some(AppCommand::Paste)
    );
}

#[test]
fn escape_leaves_insert_and_visual_but_is_unhandled_in_normal() {
    assert_eq!(
        Keymap::map(Mode::Insert, &key("escape")),
        Some(AppCommand::Editor(Command::EnterMode(Mode::Normal)))
    );
    assert_eq!(
        Keymap::map(Mode::Visual(VisualMode::Character), &key("escape")),
        Some(AppCommand::Editor(Command::EnterMode(Mode::Normal)))
    );
    assert_eq!(Keymap::map(Mode::Normal, &key("escape")), None);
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
            Keymap::map(Mode::Normal, &key(chord)),
            Some(AppCommand::Editor(Command::Move {
                motion,
                count: 1,
                extend: false,
            })),
            "chord {chord}"
        );
    }
    assert_eq!(
        Keymap::map(Mode::Normal, &key("i")),
        Some(AppCommand::Editor(Command::EnterMode(Mode::Insert)))
    );
    assert_eq!(
        Keymap::map(Mode::Normal, &key("a")),
        Some(AppCommand::AppendAfterCursor)
    );
    assert_eq!(
        Keymap::map(Mode::Normal, &key("x")),
        Some(AppCommand::Editor(Command::Backspace))
    );
    assert_eq!(
        Keymap::map(Mode::Normal, &key("v")),
        Some(AppCommand::Editor(Command::EnterMode(Mode::Visual(
            VisualMode::Character
        ))))
    );
    // Normal-mode letters are not typed text.
    assert_eq!(Keymap::map(Mode::Normal, &key_char("z", "z")), None);
}

#[test]
fn undo_redo_save_and_shift_extension() {
    assert_eq!(
        Keymap::map(Mode::Normal, &ctrl("z", false)),
        Some(AppCommand::Editor(Command::Undo))
    );
    assert_eq!(
        Keymap::map(Mode::Normal, &ctrl("z", true)),
        Some(AppCommand::Editor(Command::Redo))
    );
    assert_eq!(
        Keymap::map(Mode::Normal, &ctrl("y", false)),
        Some(AppCommand::Editor(Command::Redo))
    );
    assert_eq!(
        Keymap::map(Mode::Normal, &ctrl("s", false)),
        Some(AppCommand::Save)
    );
    assert_eq!(
        Keymap::map(Mode::Insert, &ctrl("z", false)),
        Some(AppCommand::Editor(Command::Undo))
    );

    let mut shift_right = key("right");
    shift_right.modifiers.shift = true;
    assert_eq!(
        Keymap::map(Mode::Insert, &shift_right),
        Some(AppCommand::Editor(Command::Move {
            motion: Motion::Right,
            count: 1,
            extend: true,
        }))
    );
    assert_eq!(
        Keymap::map(Mode::Visual(VisualMode::Character), &key("j")),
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
        Keymap::map_with(Mode::Normal, &key("j"), &bindings),
        Some(AppCommand::ScrollPage(1))
    );
    assert_eq!(Keymap::map_with(Mode::Normal, &key("h"), &bindings), None);
}

#[test]
fn keymap_commands_drive_editor_state_transitions() {
    let mut editor = Editor::new("abc");
    let insert = Keymap::map(Mode::Normal, &key("i")).unwrap();
    assert!(insert.execute_on_editor(&mut editor));
    assert_eq!(editor.mode(), Mode::Insert);

    let typed = Keymap::map(Mode::Insert, &key_char("z", "é")).unwrap();
    assert!(typed.execute_on_editor(&mut editor));
    assert_eq!(editor.text(), "éabc");

    let escape = Keymap::map(Mode::Insert, &key("escape")).unwrap();
    assert!(escape.execute_on_editor(&mut editor));
    assert_eq!(editor.mode(), Mode::Normal);

    // 'x' deletes the character under the cursor in normal mode.
    let delete = Keymap::map(Mode::Normal, &key("x")).unwrap();
    assert!(delete.execute_on_editor(&mut editor));
    assert_eq!(editor.text(), "abc");

    let undo = Keymap::map(Mode::Normal, &ctrl("z", false)).unwrap();
    assert!(undo.execute_on_editor(&mut editor));
    assert_eq!(editor.text(), "\u{e9}abc");

    let redo = Keymap::map(Mode::Normal, &ctrl("z", true)).unwrap();
    assert!(redo.execute_on_editor(&mut editor));
    assert_eq!(editor.text(), "abc");
}

#[test]
fn append_enters_insert_after_cursor_and_visual_selects() {
    let mut editor = Editor::new("ab");
    let append = Keymap::map(Mode::Normal, &key("a")).unwrap();
    assert!(append.execute_on_editor(&mut editor));
    assert_eq!(editor.mode(), Mode::Insert);
    assert_eq!(editor.cursor_offset(), 1);
    let typed = Keymap::map(Mode::Insert, &key_char("X", "X")).unwrap();
    assert!(typed.execute_on_editor(&mut editor));
    assert_eq!(editor.text(), "aXb");

    let mut visual = Editor::new("one two");
    let enter_visual = Keymap::map(Mode::Normal, &key("v")).unwrap();
    assert!(enter_visual.execute_on_editor(&mut visual));
    let extend = Keymap::map(visual.mode(), &key("l")).unwrap();
    assert!(extend.execute_on_editor(&mut visual));
    assert_eq!(visual.selection().ranges, vec![TextRange::new(0, 2)]);
    let escape = Keymap::map(visual.mode(), &key("escape")).unwrap();
    assert!(escape.execute_on_editor(&mut visual));
    assert_eq!(visual.mode(), Mode::Normal);
}

#[test]
fn plain_text_rejects_control_modifiers_and_handles_fallbacks() {
    for modifiers in [
        KeyModifiers {
            control: true,
            ..Default::default()
        },
        KeyModifiers {
            platform: true,
            ..Default::default()
        },
        KeyModifiers {
            alt: true,
            ..Default::default()
        },
        KeyModifiers {
            function: true,
            ..Default::default()
        },
    ] {
        assert_eq!(KeyInput::new("a", Some("a"), modifiers).plain_text(), None);
    }

    assert_eq!(
        KeyInput::new("space", None::<String>, KeyModifiers::default()).plain_text(),
        Some(String::from(" "))
    );
    let mut shift_a = key("a");
    shift_a.modifiers.shift = true;
    assert_eq!(shift_a.plain_text(), Some(String::from("A")));
    let mut shift_one = key("1");
    shift_one.modifiers.shift = true;
    assert_eq!(shift_one.plain_text(), Some(String::from("1")));
    assert_eq!(key("enter").plain_text(), None);
    assert_eq!(key("f5").plain_text(), None);
    assert_eq!(
        KeyInput::new("x", Some("\n"), KeyModifiers::default()).plain_text(),
        Some(String::from("x"))
    );
    assert_eq!(
        KeyInput::new("x", Some(""), KeyModifiers::default()).plain_text(),
        Some(String::from("x"))
    );
    assert_eq!(
        KeyInput::new("\n", None::<String>, KeyModifiers::default()).plain_text(),
        None
    );
    assert_eq!(
        KeyInput::new("dead", Some("é"), KeyModifiers::default()).plain_text(),
        Some(String::from("é"))
    );
}

#[test]
fn key_chords_normalize_control_platform_and_modifier_order() {
    let mut input = KeyInput::new(
        "Z",
        None::<String>,
        KeyModifiers {
            control: true,
            alt: true,
            shift: true,
            ..Default::default()
        },
    );
    assert_eq!(input.chord(), "ctrl-alt-shift-z");
    input.modifiers.control = false;
    input.modifiers.platform = true;
    assert_eq!(input.chord(), "ctrl-alt-shift-z");
    input.modifiers = KeyModifiers::default();
    assert_eq!(input.chord(), "z");
}

#[test]
fn default_keymap_covers_global_and_mode_specific_bindings() {
    assert_eq!(
        Keymap::map(Mode::Normal, &key("home")),
        Some(AppCommand::Editor(Command::Move {
            motion: Motion::LineStart,
            count: 1,
            extend: false
        }))
    );
    assert_eq!(
        Keymap::map(Mode::Insert, &key("end")),
        Some(AppCommand::Editor(Command::Move {
            motion: Motion::LineEnd,
            count: 1,
            extend: false
        }))
    );
    assert_eq!(
        Keymap::map(Mode::Normal, &ctrl("a", false)),
        Some(AppCommand::Editor(Command::SelectAll))
    );
    assert_eq!(
        Keymap::map(Mode::Normal, &ctrl("c", false)),
        Some(AppCommand::Copy)
    );
    assert_eq!(
        Keymap::map(Mode::Normal, &ctrl("x", false)),
        Some(AppCommand::Cut)
    );
    assert_eq!(
        Keymap::map(Mode::Normal, &key("pageup")),
        Some(AppCommand::ScrollPage(-1))
    );
    assert_eq!(
        Keymap::map(Mode::Normal, &key("pagedown")),
        Some(AppCommand::ScrollPage(1))
    );
    assert_eq!(
        Keymap::map(Mode::Normal, &key("shift-v")),
        Some(AppCommand::Editor(Command::EnterMode(Mode::Visual(
            VisualMode::Linewise
        ))))
    );
    assert_eq!(
        Keymap::map(Mode::Normal, &key("delete")),
        Some(AppCommand::Editor(Command::DeleteForward))
    );
    assert_eq!(
        Keymap::map(Mode::Normal, &key("backspace")),
        Some(AppCommand::Editor(Command::Backspace))
    );
    assert_eq!(
        Keymap::map(Mode::Insert, &key("delete")),
        Some(AppCommand::Editor(Command::DeleteForward))
    );
    assert_eq!(
        Keymap::map(Mode::Visual(VisualMode::Linewise), &key("x")),
        Some(AppCommand::Editor(Command::DeleteSelection))
    );
    assert_eq!(
        Keymap::map(Mode::Visual(VisualMode::Character), &key("v")),
        Some(AppCommand::Editor(Command::EnterMode(Mode::Normal)))
    );
    assert_eq!(
        Keymap::map(Mode::Normal, &key("$")),
        Some(AppCommand::Editor(Command::Move {
            motion: Motion::LineEnd,
            count: 1,
            extend: false
        }))
    );
    assert_eq!(
        Keymap::map(Mode::Normal, &key("0")),
        Some(AppCommand::Editor(Command::Move {
            motion: Motion::LineStart,
            count: 1,
            extend: false
        }))
    );
}

#[test]
fn custom_keymap_insert_fallback_and_binding_mode_matching() {
    let bindings = [
        BindingSpec {
            mode: BindingMode::Any,
            chord: "ctrl-k",
            behavior: KeyBehavior::ScrollPage(2),
        },
        BindingSpec {
            mode: BindingMode::Visual,
            chord: "z",
            behavior: KeyBehavior::Undo,
        },
    ];
    assert_eq!(
        Keymap::map_with(Mode::Normal, &ctrl("k", false), &bindings),
        Some(AppCommand::ScrollPage(2))
    );
    assert_eq!(
        Keymap::map_with(Mode::Insert, &ctrl("k", false), &bindings),
        Some(AppCommand::ScrollPage(2))
    );
    assert_eq!(
        Keymap::map_with(Mode::Visual(VisualMode::Character), &key("z"), &bindings),
        Some(AppCommand::Editor(Command::Undo))
    );
    assert_eq!(Keymap::map_with(Mode::Normal, &key("z"), &bindings), None);
    assert_eq!(
        Keymap::map_with(Mode::Insert, &key_char("q", "q"), &[]),
        Some(AppCommand::Editor(Command::InsertText("q".into())))
    );
    assert_eq!(
        Keymap::map_with(Mode::Normal, &key_char("q", "q"), &[]),
        None
    );
}

#[test]
fn host_key_commands_are_not_applied_to_editor() {
    let mut editor = Editor::new("text");
    for command in [
        AppCommand::Paste,
        AppCommand::Copy,
        AppCommand::Cut,
        AppCommand::Save,
        AppCommand::ScrollPage(1),
    ] {
        assert!(!command.execute_on_editor(&mut editor));
    }
    assert_eq!(editor.text(), "text");
    assert_eq!(editor.version(), 0);
}

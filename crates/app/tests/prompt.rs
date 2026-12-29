use super::*;
use crate::keymap::{KeyInput, KeyModifiers};

fn key(name: &str) -> KeyInput {
    KeyInput::new(name, None::<String>, KeyModifiers::default())
}

fn key_char(name: &str, ch: &str) -> KeyInput {
    KeyInput::new(name, Some(ch), KeyModifiers::default())
}

fn ctrl(name: &str) -> KeyInput {
    KeyInput::new(
        name,
        None::<String>,
        KeyModifiers {
            control: true,
            ..Default::default()
        },
    )
}

#[test]
fn buffer_supports_unicode_editing_and_cursor_movement() {
    let mut buffer = PromptBuffer::new();
    assert!(buffer.insert("hé"));
    assert!(buffer.insert("llo"));
    assert_eq!(buffer.text(), "héllo");
    assert_eq!(buffer.cursor(), "héllo".len());

    assert!(buffer.move_left());
    assert!(buffer.backspace());
    assert_eq!(buffer.text(), "hélo");
    assert_eq!(buffer.cursor(), 4);

    assert!(buffer.move_home());
    assert!(buffer.delete_forward());
    assert_eq!(buffer.text(), "élo");
    assert!(buffer.move_end());
    assert!(buffer.insert("!"));
    assert_eq!(buffer.text(), "élo!");
    assert!(buffer.backspace());
    assert!(buffer.backspace());
    assert!(buffer.backspace());
    assert!(buffer.backspace());
    assert!(!buffer.backspace());
    assert_eq!(buffer.text(), "");
}

#[test]
fn buffer_filters_control_text_from_paste_and_replaces_utf16_range() {
    let mut buffer = PromptBuffer::new();
    assert!(!buffer.insert("\r\n\t"));
    assert!(buffer.insert("path/\nfile"));
    assert_eq!(buffer.text(), "path/file");

    let mut utf16 = PromptBuffer::from_text("héllo");
    assert_eq!(utf16.byte_from_utf16(0), 0);
    assert_eq!(utf16.byte_from_utf16(1), 1);
    assert_eq!(utf16.byte_from_utf16(2), 3);
    assert!(utf16.replace_utf16_range(1..2, "e"));
    assert_eq!(utf16.text(), "hello");
}

#[test]
fn prompt_key_mapping_handles_submit_cancel_paste_and_arrows() {
    assert_eq!(
        map_prompt_key(&key_char("a", "a")),
        PromptKeyEvent::Insert("a".into())
    );
    assert_eq!(map_prompt_key(&ctrl("v")), PromptKeyEvent::PasteRequested);
    assert_eq!(
        map_prompt_key(&key("enter")),
        PromptKeyEvent::Submit { reverse: false }
    );
    let mut shift_enter = key("enter");
    shift_enter.modifiers.shift = true;
    assert_eq!(
        map_prompt_key(&shift_enter),
        PromptKeyEvent::Submit { reverse: true }
    );
    assert_eq!(map_prompt_key(&key("escape")), PromptKeyEvent::Cancel);
    assert_eq!(map_prompt_key(&key("backspace")), PromptKeyEvent::Backspace);
    assert_eq!(
        map_prompt_key(&key("delete")),
        PromptKeyEvent::DeleteForward
    );
    assert_eq!(map_prompt_key(&key("left")), PromptKeyEvent::MoveLeft);
    assert_eq!(map_prompt_key(&key("right")), PromptKeyEvent::MoveRight);
    assert_eq!(map_prompt_key(&key("home")), PromptKeyEvent::MoveHome);
    assert_eq!(map_prompt_key(&key("end")), PromptKeyEvent::MoveEnd);
    assert_eq!(
        map_prompt_key(&KeyInput::new(
            "c",
            None::<String>,
            KeyModifiers {
                alt: true,
                ..Default::default()
            }
        )),
        PromptKeyEvent::ToggleCase
    );
}

#[test]
fn apply_buffer_key_edits_only_for_buffer_events() {
    let mut buffer = PromptBuffer::from_text("");
    assert!(apply_buffer_key(
        &mut buffer,
        &PromptKeyEvent::Insert("abc".into())
    ));
    assert!(apply_buffer_key(&mut buffer, &PromptKeyEvent::MoveLeft));
    assert!(apply_buffer_key(&mut buffer, &PromptKeyEvent::Backspace));
    assert_eq!(buffer.text(), "ac");
    assert!(!apply_buffer_key(
        &mut buffer,
        &PromptKeyEvent::Submit { reverse: false }
    ));
    assert!(!apply_buffer_key(&mut buffer, &PromptKeyEvent::Cancel));
    assert_eq!(buffer.cursor(), 1);
}

#[test]
fn display_with_caret_and_preview_marks_cursor_position() {
    let mut buffer = PromptBuffer::from_text("find");
    buffer.move_left();
    buffer.move_left();
    assert_eq!(buffer.display_with_caret(None), "fi▏nd");
    assert_eq!(buffer.display_with_caret(Some("日")), "fi▏日nd");
}

#[test]
fn parse_path_trims_and_rejects_empty_values() {
    assert_eq!(
        parse_path("  /tmp/demo.rs \n"),
        Some(PathBuf::from("/tmp/demo.rs"))
    );
    assert_eq!(parse_path("   "), None);
    assert_eq!(parse_path(""), None);
}

#[test]
fn save_as_prompt_state_prefills_existing_path() {
    let buffer = PromptBuffer::from_text("/tmp/existing.rs");
    assert_eq!(buffer.text(), "/tmp/existing.rs");
    assert_eq!(buffer.cursor(), buffer.text().len());
    assert_eq!(
        parse_path(buffer.text()),
        Some(PathBuf::from("/tmp/existing.rs"))
    );
    let label: &'static str = PromptKind::SaveAs.into();
    assert_eq!(label, "Save as");
}

#[test]
fn prompt_buffer_cursor_boundaries_and_flags() {
    let mut buffer = PromptBuffer::new();
    assert!(buffer.is_empty());
    assert!(!buffer.move_left());
    assert!(!buffer.move_home());
    assert!(!buffer.delete_forward());
    assert!(!buffer.backspace());
    assert!(!buffer.move_right());
    assert!(!buffer.move_end());

    assert!(buffer.insert("ab"));
    assert!(!buffer.is_empty());
    assert!(!buffer.move_right());
    assert!(!buffer.move_end());
    assert!(buffer.move_home());
    assert!(!buffer.move_home());
    assert!(buffer.move_right());
    assert!(buffer.move_end());
    assert!(!buffer.move_end());
    buffer.move_home();
    buffer.delete_forward();
    assert_eq!(buffer.text(), "b");
    assert_eq!(buffer.cursor(), 0);
}

#[test]
fn prompt_buffer_utf16_replacement_filters_controls_and_handles_surrogates() {
    let mut buffer = PromptBuffer::from_text("a😀b");
    assert_eq!(buffer.byte_from_utf16(0), 0);
    assert_eq!(buffer.byte_from_utf16(1), 1);
    assert_eq!(buffer.byte_from_utf16(2), 5);
    assert_eq!(buffer.byte_from_utf16(4), 6);
    assert_eq!(buffer.byte_from_utf16(99), 6);

    assert!(!buffer.replace_utf16_range(1..1, ""));
    assert!(buffer.replace_utf16_range(1..3, "X"));
    assert_eq!(buffer.text(), "aXb");
    assert_eq!(buffer.cursor(), 2);

    assert!(buffer.replace_utf16_range(1..2, ""));
    assert_eq!(buffer.text(), "ab");
    assert_eq!(buffer.cursor(), 1);

    assert!(buffer.replace_utf16_range(std::ops::Range { start: 2, end: 1 }, "!\n?"));
    assert_eq!(buffer.text(), "ab!?");
    assert_eq!(buffer.cursor(), 4);
}

#[test]
fn prompt_kinds_and_display_filter_control_preview() {
    let find: &'static str = PromptKind::Find.into();
    let save_as: &'static str = PromptKind::SaveAs.into();
    let open: &'static str = PromptKind::Open.into();
    assert_eq!(find, "Find");
    assert_eq!(save_as, "Save as");
    assert_eq!(open, "Open");

    let mut buffer = PromptBuffer::from_text("abc");
    buffer.move_left();
    assert_eq!(buffer.display_with_caret(Some("x\ny\r")), "ab▏xyc");
}

#[test]
fn prompt_key_mapping_handles_aliases_and_ignores_unhandled_keys() {
    assert_eq!(
        map_prompt_key(&key("RETURN")),
        PromptKeyEvent::Submit { reverse: false }
    );
    assert_eq!(map_prompt_key(&key("up")), PromptKeyEvent::Ignore);
    assert_eq!(map_prompt_key(&key("f5")), PromptKeyEvent::Ignore);
    let mut alt_enter = key("enter");
    alt_enter.modifiers.alt = true;
    assert_eq!(
        map_prompt_key(&alt_enter),
        PromptKeyEvent::Submit { reverse: false }
    );
    let mut ctrl_alt_c = key("c");
    ctrl_alt_c.modifiers.control = true;
    ctrl_alt_c.modifiers.alt = true;
    assert_eq!(map_prompt_key(&ctrl_alt_c), PromptKeyEvent::Ignore);
    let mut ctrl_left = key("left");
    ctrl_left.modifiers.control = true;
    assert_eq!(map_prompt_key(&ctrl_left), PromptKeyEvent::Ignore);
    let mut platform_v = key("v");
    platform_v.modifiers.platform = true;
    assert_eq!(map_prompt_key(&platform_v), PromptKeyEvent::PasteRequested);
}

#[test]
fn apply_buffer_key_covers_every_navigation_event() {
    let mut buffer = PromptBuffer::from_text("ab");
    assert!(apply_buffer_key(&mut buffer, &PromptKeyEvent::MoveLeft));
    assert!(apply_buffer_key(&mut buffer, &PromptKeyEvent::MoveHome));
    assert!(apply_buffer_key(&mut buffer, &PromptKeyEvent::MoveRight));
    assert!(apply_buffer_key(
        &mut buffer,
        &PromptKeyEvent::DeleteForward
    ));
    assert_eq!(buffer.text(), "a");
    assert!(apply_buffer_key(&mut buffer, &PromptKeyEvent::Backspace));
    assert_eq!(buffer.text(), "");
    assert!(apply_buffer_key(
        &mut buffer,
        &PromptKeyEvent::Insert("a".into())
    ));
    assert!(apply_buffer_key(&mut buffer, &PromptKeyEvent::MoveHome));
    assert!(apply_buffer_key(
        &mut buffer,
        &PromptKeyEvent::Insert("z".into())
    ));
    assert!(apply_buffer_key(&mut buffer, &PromptKeyEvent::MoveEnd));
    assert_eq!(buffer.text(), "za");
    assert_eq!(buffer.cursor(), 2);
    for event in [
        PromptKeyEvent::PasteRequested,
        PromptKeyEvent::Submit { reverse: true },
        PromptKeyEvent::Cancel,
        PromptKeyEvent::ToggleCase,
        PromptKeyEvent::Ignore,
    ] {
        assert!(!apply_buffer_key(&mut buffer, &event));
    }
    assert_eq!(buffer.text(), "za");
}

use super::*;
use editor::Mode;
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_path(name: &str) -> std::path::PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock after epoch")
        .as_nanos();
    std::env::temp_dir().join(format!(
        "manja-shell-test-{name}-{}-{nanos}.txt",
        std::process::id()
    ))
}

#[test]
fn pasted_text_normalizes_to_editor_line_ending() {
    assert_eq!(
        clipboard::normalize_pasted_text("a\r\nb\rc", editor::LineEnding::Lf),
        "a\nb\nc"
    );
    assert_eq!(
        clipboard::normalize_pasted_text("a\r\nb\nc", editor::LineEnding::CrLf),
        "a\r\nb\r\nc"
    );
}

#[test]
fn mode_and_editor_commands_route_through_keymap() {
    let mut editor = Editor::new("one");
    assert_eq!(editor.mode(), Mode::Normal);
    let input = KeyInput::new("i", None::<String>, KeyModifiers::default());
    let command = keymap::Keymap::map(editor.mode(), &input).unwrap();
    assert!(command.execute_on_editor(&mut editor));
    assert_eq!(editor.mode(), Mode::Insert);
    let esc = KeyInput::new("escape", None::<String>, KeyModifiers::default());
    let command = keymap::Keymap::map(editor.mode(), &esc).unwrap();
    assert!(command.execute_on_editor(&mut editor));
    assert_eq!(editor.mode(), Mode::Normal);
}

#[test]
fn prompt_escape_closes_prompt_before_mode_change() {
    let mut editor = Editor::new("abc");
    editor.set_mode(Mode::Insert);
    let input = KeyInput::new("escape", None::<String>, KeyModifiers::default());
    // While a prompt is active the shell routes Escape to the prompt
    // handler; the editor mode remains Insert.
    assert_eq!(prompt::map_prompt_key(&input), PromptKeyEvent::Cancel);
    assert_eq!(editor.mode(), Mode::Insert);
    // Without a prompt, the editor keymap handles Escape as a mode change.
    let command = keymap::Keymap::map(editor.mode(), &input).unwrap();
    assert!(command.execute_on_editor(&mut editor));
    assert_eq!(editor.mode(), Mode::Normal);
}

#[test]
fn open_missing_path_reports_error_and_keeps_document() {
    let mut editor = Editor::new("keep this document");
    let missing = temp_path("missing-open");
    let error = try_open_document(&mut editor, &missing.display().to_string())
        .expect_err("missing file must fail");
    assert!(error.starts_with("Open failed:"), "{error}");
    assert_eq!(editor.text(), "keep this document");
    assert_eq!(editor.path(), None);
}

#[test]
fn open_empty_path_is_rejected_without_touching_document() {
    let mut editor = Editor::new("unchanged");
    let error = try_open_document(&mut editor, "   ").expect_err("empty path must fail");
    assert_eq!(error, "Open skipped: empty path");
    assert_eq!(editor.text(), "unchanged");
}

#[test]
fn open_valid_path_replaces_document_and_resets_mode() {
    let path = temp_path("open-valid");
    std::fs::write(&path, "line one\nline two\n").expect("write fixture");
    let mut editor = Editor::new("old");
    editor.set_mode(Mode::Insert);
    let status =
        try_open_document(&mut editor, &format!("  {}  ", path.display())).expect("open fixture");
    let _ = std::fs::remove_file(&path);
    assert!(status.starts_with("Opened "));
    assert_eq!(editor.text(), "line one\nline two\n");
    assert_eq!(editor.path(), Some(path.as_path()));
    assert_eq!(editor.mode(), Mode::Normal);
}

#[test]
fn save_as_writes_and_errors_keep_document() {
    let path = temp_path("save-as");
    let mut editor = Editor::new("saved text");
    let status = try_save_document(&mut editor, &format!(" {} ", path.display())).expect("save-as");
    assert_eq!(status, format!("Saved {}", path.display()));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "saved text");
    assert_eq!(editor.path(), Some(path.as_path()));
    assert!(!editor.is_dirty());
    let _ = std::fs::remove_file(&path);

    let mut editor = Editor::new("keep me");
    let missing_dir = temp_path("no-such-dir").join("file.txt");
    let error = try_save_document(&mut editor, &missing_dir.display().to_string())
        .expect_err("missing directory must fail");
    assert!(error.starts_with("Save failed:"), "{error}");
    assert_eq!(editor.text(), "keep me");
    assert_eq!(editor.path(), None);
}

#[test]
fn clipboard_failure_and_error_status_messages() {
    assert_eq!(
        clipboard_failure_status("Copy", ClipboardFailure::NoSelection),
        "Copy skipped: no selection"
    );
    assert_eq!(
        clipboard_failure_status("Cut", ClipboardFailure::Unavailable),
        "Cut skipped: clipboard unavailable"
    );
    assert_eq!(
        clipboard_failure_status("Paste", ClipboardFailure::NoText),
        "Paste skipped: clipboard has no text"
    );
    assert_eq!(
        clipboard_failure_status("Paste", ClipboardFailure::Failed(String::from("boom"))),
        "Paste failed: boom"
    );
    assert_eq!(
        clipboard_error_status("Paste", ClipboardError::Unavailable),
        "Paste skipped: clipboard unavailable"
    );
    assert_eq!(
        clipboard_error_status("Paste", ClipboardError::Failed(String::from("io"))),
        "Paste failed: io"
    );
}

#[test]
fn save_as_empty_path_is_rejected_without_touching_document() {
    let mut editor = Editor::new("keep me");
    let error = try_save_document(&mut editor, "   ").expect_err("empty path");
    assert_eq!(error, "Save-as skipped: empty path");
    assert_eq!(editor.text(), "keep me");
    assert_eq!(editor.path(), None);
}

#[test]
fn utf16_byte_conversion_helpers_snap_and_clamp() {
    let text = "a😀b";
    assert_eq!(utf16_offset_for_byte(text, 0), 0);
    assert_eq!(utf16_offset_for_byte(text, 1), 1);
    assert_eq!(utf16_offset_for_byte(text, 2), 1);
    assert_eq!(utf16_offset_for_byte(text, 5), 3);
    assert_eq!(utf16_offset_for_byte(text, 999), 4);

    assert_eq!(byte_from_utf16(text, 0), 0);
    assert_eq!(byte_from_utf16(text, 1), 1);
    assert_eq!(byte_from_utf16(text, 2), 5);
    assert_eq!(byte_from_utf16(text, 3), 5);
    assert_eq!(byte_from_utf16(text, 4), 6);
    assert_eq!(byte_from_utf16(text, 999), 6);
}

#[test]
fn key_input_from_keystroke_preserves_key_and_modifiers() {
    let keystroke = gpui::Keystroke {
        modifiers: gpui::Modifiers {
            control: true,
            alt: true,
            shift: true,
            ..Default::default()
        },
        key: String::from("k"),
        key_char: Some(String::from("K")),
    };
    let input = key_input_from_keystroke(&keystroke);
    assert_eq!(input.key, "k");
    assert_eq!(input.key_char.as_deref(), Some("K"));
    assert!(input.modifiers.control);
    assert!(input.modifiers.alt);
    assert!(input.modifiers.shift);
    assert!(!input.modifiers.platform);
}

use super::*;

#[test]
fn initial_state_is_ready() {
    let model = ShellModel::new();
    assert_eq!(model.status(), "Ready");
    assert!(!model.palette_visible());
    assert_eq!(model.command_count(), 0);
}

#[test]
fn quit_and_close_request_window_effects() {
    let mut model = ShellModel::new();
    assert_eq!(model.apply(ShellCommand::Quit), ShellEffect::Quit);
    assert_eq!(model.status(), "Quitting");
    assert_eq!(
        model.apply(ShellCommand::CloseWindow),
        ShellEffect::CloseWindow
    );
    assert_eq!(model.command_count(), 2);
}

#[test]
fn document_commands_report_placeholder_status() {
    let mut model = ShellModel::new();
    for (command, expected) in [
        (
            ShellCommand::NewDocument,
            "New document requested (editor not attached)",
        ),
        (
            ShellCommand::OpenDocument,
            "Open document requested (editor not attached)",
        ),
        (
            ShellCommand::SaveDocument,
            "Save document requested (editor not attached)",
        ),
    ] {
        assert_eq!(model.apply(command), ShellEffect::None);
        assert_eq!(model.status(), expected);
    }
    assert_eq!(model.command_count(), 3);
}

#[test]
fn palette_toggles() {
    let mut model = ShellModel::new();
    assert_eq!(
        model.apply(ShellCommand::ToggleCommandPalette),
        ShellEffect::None
    );
    assert!(model.palette_visible());
    assert_eq!(
        model.apply(ShellCommand::ToggleCommandPalette),
        ShellEffect::None
    );
    assert!(!model.palette_visible());
}

#[test]
fn boom_exits_cleanly_without_panicking() {
    let mut model = ShellModel::new();
    assert_eq!(model.apply(ShellCommand::Boom), ShellEffect::Quit);
    assert!(model.status().contains("boom"));
    assert!(model.status().contains("without panic"));
}

#[test]
fn default_matches_new_and_set_status_overrides_text() {
    let mut model = ShellModel::default();
    assert_eq!(model.status(), ShellModel::new().status());
    model.set_status("Custom status");
    assert_eq!(model.status(), "Custom status");
    assert!(!model.palette_visible());
    assert_eq!(model.command_count(), 0);
}

#[test]
fn save_as_and_find_commands_update_status_without_effects() {
    let mut model = ShellModel::new();
    assert_eq!(model.apply(ShellCommand::SaveDocumentAs), ShellEffect::None);
    assert_eq!(model.status(), "Save-as requested");
    assert_eq!(model.apply(ShellCommand::FindInDocument), ShellEffect::None);
    assert_eq!(model.status(), "Find requested");
    assert_eq!(model.command_count(), 2);
}

#[test]
fn palette_toggle_updates_placeholder_status_text() {
    let mut model = ShellModel::new();
    model.apply(ShellCommand::ToggleCommandPalette);
    assert_eq!(model.status(), "Command palette opened (placeholder)");
    model.apply(ShellCommand::ToggleCommandPalette);
    assert_eq!(model.status(), "Command palette closed");
    assert_eq!(model.command_count(), 2);
}

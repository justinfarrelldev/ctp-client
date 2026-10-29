//! Source-sized leader field geometry and native editing regressions.

use super::*;

#[test]
fn new_game_leader_name_uses_original_field_style() {
    let screen = screen_for(
        ShellScreenId::NewGame,
        &GameSetupState::default(),
        &ShellOptionsState::default(),
    );
    let leader_field = screen
        .find_accessible("Leader Name")
        .expect("new-game screen should include the editable leader name field");

    let style = text_field_style(leader_field.kind())
        .expect("new-game leader field should expose original text-field style");
    assert_eq!(
        style,
        ShellTextFieldStyle::new_game_field(),
        "new-game leader field should preserve the original FIELD bevel styling"
    );
    assert_eq!(
        style.background_color(),
        (255_u8, 255_u8, 255_u8),
        "original CTP2 leader field should use the native white edit-control background"
    );
    assert_eq!(
        style.font_scale_percent(),
        100_u32,
        "source-sized leader-name font must not receive a second arbitrary shrink"
    );
    assert_eq!(
        style.edit_rect(leader_field.rect()),
        MenuRect::new(250, 154, 300, 16),
        "new-game text field should shrink the native EDIT area to the original one-line height"
    );
    assert_eq!(
        style.bevel_rect(leader_field.rect()),
        MenuRect::new(248, 152, 304, 20),
        "new-game text field should draw the original 2px bevel around the resized EDIT area"
    );
    assert_eq!(
        style.interaction_rect(leader_field.rect()),
        MenuRect::new(248, 152, 304, 22),
        "new-game text fields should accept clicks in the original LDL field and visible bevel bounds"
    );
}

#[test]
fn first_backspace_after_focusing_leader_name_removes_one_character() {
    let mut model = SinglePlayerShellModel::default();

    assert_eq!(
        model.apply_action(ShellAction::FocusLeaderName),
        ShellFlowOutcome::Continue,
        "leader field focus should keep the current shell open"
    );
    model.backspace_text();
    assert_eq!(
        model.setup().leader_name(),
        "Julius Caesa",
        "first Backspace after focusing should remove one character, not clear the whole default leader name"
    );
}

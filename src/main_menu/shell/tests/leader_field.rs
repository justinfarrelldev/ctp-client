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
fn new_game_leader_heading_clears_the_input_bevel() {
    let screen = screen_for(
        ShellScreenId::NewGame,
        &GameSetupState::default(),
        &ShellOptionsState::default(),
    );
    let heading = screen
        .find_accessible("Leader Name Label")
        .expect("New Game leader heading");
    let field = screen
        .find_accessible("Leader Name")
        .expect("New Game leader input");
    let layout = match heading.kind() {
        ShellControlKind::Label { layout } => Some(layout),
        ShellControlKind::Button(_)
        | ShellControlKind::TextField { .. }
        | ShellControlKind::Slider { .. }
        | ShellControlKind::Switch { .. }
        | ShellControlKind::ListBoxChrome { .. }
        | ShellControlKind::ListItem { .. } => None,
    }
    .expect("leader heading must remain a static label");
    let style = text_field_style(field.kind()).expect("leader input style");
    let text_rect = layout.text_rect(heading.rect());
    let bevel = style.bevel_rect(field.rect());
    assert_eq!(
        heading.rect(),
        MenuRect::new(250, 140, 300, 20),
        "retain the original LDL anchor; only the drawing offset changes"
    );
    assert_eq!(
        text_rect,
        MenuRect::new(250, 130, 300, 20),
        "raise this heading by the same ten logical pixels as other setup headers"
    );
    assert!(
        text_rect.y + i32::try_from(text_rect.height).expect("bounded heading height")
            <= bevel.y - 2_i32,
        "the complete heading rectangle must clear the visible input bevel by two pixels"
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

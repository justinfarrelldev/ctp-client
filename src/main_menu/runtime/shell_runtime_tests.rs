//! Unit tests for shell runtime effect queuing.

use std::path::PathBuf;
use crate::main_menu::MainMenuModel;

use super::sound::ShellRuntimeSound;
use super::*;

#[test]
fn fps_native_toggle_queues_persistence_and_preserves_gameplay_handoff() {
    let mut state=ShellRuntimeState::new();
    let model=test_model();
    let before=state.gameplay_graphics();
    state.model.apply_action(ShellAction::Navigate(ShellScreenId::Graphics));
    let screen=current_screen(&state.model);
    let control=screen.find_accessible("Show FPS").expect("themed checkbox");
    let rect=screen_rect(&screen,control.rect());
    click(&mut state,&model,rect.x+3_i32,rect.y+3_i32);
    assert!(state.show_fps(),"native source-derived click toggles FPS, not City Names");
    let effects=state.take_effects();
    assert!(effects.persisted_options.expect("queued mocked profile write").graphics.show_fps,"persist after explicit toggle");
    let mut expected=before;expected.show_fps=true;
    assert_eq!(state.gameplay_graphics(),expected,"launch inherits exact selection without replacing other preferences");
    state.update_show_fps(false);
    assert!(!state.show_fps(),"return from gameplay copies the latest local choice");
    assert!(!state.take_effects().persisted_options.expect("return handoff").graphics.show_fps,"calling menu cannot overwrite gameplay choice with stale flag");
}

/// Clicks a shell point and ignores non-terminal navigation results.
fn click(state: &mut ShellRuntimeState, _model: &MainMenuModel, x: i32, y: i32) {
    assert!(
        state.click_shell(x, y).action.is_none(),
        "shell setup clicks should not exit the menu loop"
    );
}

/// Resolves a semantic control before delivering its real native pointer event.
fn click_accessible(state: &mut ShellRuntimeState, name: &str) {
    let screen = current_screen(&state.model);
    let rect = screen_rect(&screen, screen.find_accessible(name).expect("native control").rect());
    assert!(state.click_shell(rect.x.saturating_add(5_i32), rect.y.saturating_add(5_i32)).action.is_none(), "nonterminal native choice");
}

/// Creates a runtime shell test model.
fn test_model() -> MainMenuModel {
    MainMenuModel::ctp2_landing(PathBuf::from("/tmp/ctp2-test"))
}

#[test]
fn resolution_picker_click_queues_window_resize_effect() {
    let model = test_model();
    let mut state = ShellRuntimeState::new();
    state.open_single_player();

    click(&mut state, &model, 156_i32, 276_i32);
    click(&mut state, &model, 238_i32, 228_i32);
    click_accessible(&mut state, "Change Resolution");
    click(&mut state, &model, 303_i32, 263_i32);

    let effects = state.take_effects();
    assert_eq!(
        effects.resolution,
        Some((1024_u32, 768_u32)),
        "selecting the 1024x768 row should request an SDL window resize"
    );
}

#[test]
fn resolution_scrollbar_drag_reveals_later_mode_and_queues_resize() {
    let model = test_model();
    let mut state = ShellRuntimeState::new();
    state.open_single_player();

    click(&mut state, &model, 156_i32, 276_i32);
    click(&mut state, &model, 238_i32, 228_i32);
    click_accessible(&mut state, "Change Resolution");
    assert!(
        state.click_shell(472_i32, 262_i32).action.is_none(),
        "grabbing the visible scrollbar thumb should not exit the menu"
    );
    assert_eq!(
        state.drag_shell(472_i32, 306_i32),
        None,
        "dragging the listbox scrollbar should scroll silently"
    );
    assert_eq!(
        state.release_pointer(),
        None,
        "releasing a listbox scrollbar should not play slider-release audio"
    );
    click(&mut state, &model, 320_i32, 244_i32);

    let effects = state.take_effects();
    assert_eq!(
        effects.resolution,
        Some((1920_u32, 1200_u32)),
        "dragging the resolution scrollbar should reveal and select later legal rows"
    );
}

#[test]
fn resolution_scrollbar_click_reveals_later_mode_and_queues_resize() {
    let model = test_model();
    let mut state = ShellRuntimeState::new();
    state.open_single_player();

    click(&mut state, &model, 156_i32, 276_i32);
    click(&mut state, &model, 238_i32, 228_i32);
    click_accessible(&mut state, "Change Resolution");
    for _step in 0_usize..12_usize {
        click(&mut state, &model, 472_i32, 320_i32);
    }
    click(&mut state, &model, 320_i32, 308_i32);

    let effects = state.take_effects();
    assert_eq!(
        effects.resolution,
        Some((1920_u32, 1200_u32)),
        "scrollbar clicks should reveal and select later legal resolution rows without row spill"
    );
}

#[test]
fn leader_name_field_accepts_custom_text_after_click() {
    let model = test_model();
    let mut state = ShellRuntimeState::new();
    state.open_single_player();

    click(&mut state, &model, 644_i32, 246_i32);
    click(&mut state, &model, 300_i32, 173_i32);
    assert_eq!(
        state.focused_text_input_rect(),
        Some(crate::main_menu::MenuRect::new(250, 154, 300, 16)),
        "focusing the field should expose the native edit-control rectangle for SDL text input"
    );
    state.handle_text_input("Ninjaboy");

    assert_eq!(
        state.leader_name_for_test(),
        "Ninjaboy",
        "clicking the leader-name field should focus it and replace the default with custom text"
    );
}

#[test]
fn music_controls_queue_track_and_toggle_effects() {
    let model = test_model();
    let mut state = ShellRuntimeState::new();
    state.open_single_player();

    click(&mut state, &model, 156_i32, 276_i32);
    click(&mut state, &model, 238_i32, 318_i32);
    click(&mut state, &model, 316_i32, 217_i32);
    click(&mut state, &model, 303_i32, 303_i32);
    click(&mut state, &model, 327_i32, 330_i32);

    let effects = state.take_effects();
    assert_eq!(
        effects.music_track,
        Some(3_usize),
        "selecting the third music row should queue the Amaethon picker row for playback"
    );
    assert_eq!(
        effects.music_enabled,
        Some(false),
        "clicking Music On should queue a pause when default music is enabled"
    );
}

#[test]
fn graphics_unit_speed_slider_drags_after_pointer_capture() {
    let model = test_model();
    let mut state = ShellRuntimeState::new();
    state.open_single_player();

    click(&mut state, &model, 156_i32, 276_i32);
    click(&mut state, &model, 238_i32, 228_i32);
    click(&mut state, &model, 250_i32, 205_i32);
    assert_eq!(
        state.drag_shell(550_i32, 205_i32),
        Some(ShellRuntimeSound::SliderUp),
        "value-changing slider drags should play the original slider-up sound"
    );
    assert_eq!(
        state.release_pointer(),
        Some(ShellRuntimeSound::SliderDown),
        "releasing a captured C3Slider should play the original slider-down sound"
    );

    assert_eq!(
        state.numeric_option_for_test(ShellOptionField::UnitSpeed),
        Some(9_i32),
        "captured slider drags should update unit speed after the initial click"
    );
}

#[test]
fn sound_slider_click_queues_volume_and_persistence_effects() {
    let model = test_model();
    let mut state = ShellRuntimeState::new();
    state.open_single_player();

    click(&mut state, &model, 156_i32, 276_i32);
    click(&mut state, &model, 238_i32, 273_i32);
    click(&mut state, &model, 385_i32, 238_i32);

    let effects = state.take_effects();
    assert_eq!(
        effects.sfx_volume,
        Some(4_i32),
        "clicking inside the SFX slider should queue the computed 0-10 volume"
    );
    assert_eq!(
        effects
            .persisted_options
            .expect("volume changes should queue persisted options")
            .sound
            .sound_volume,
        4_i32,
        "SFX volume should be included in persisted CTP2 options"
    );
}

#[test]
fn custom_map_sliders_update_independent_non_persisted_setup_values() {
    let model = test_model();
    let mut state = ShellRuntimeState::new();
    state.open_single_player();

    click(&mut state, &model, 644_i32, 246_i32);
    click(&mut state, &model, 500_i32, 345_i32);
    click(&mut state, &model, 500_i32, 400_i32);
    assert_eq!(
        state.drag_shell(525_i32, 400_i32),
        Some(ShellRuntimeSound::SliderUp),
        "dragging a custom-map slider should use normal C3Slider audio"
    );
    assert_eq!(
        state.release_pointer(),
        Some(ShellRuntimeSound::SliderDown),
        "releasing a custom-map slider should use normal C3Slider release audio"
    );

    assert_eq!(
        state.custom_map_value_for_test(CustomMapField::GoodCount),
        10_i32,
        "GoodCountSlider should update its own custom-map value"
    );
    assert_eq!(
        state.custom_map_value_for_test(CustomMapField::WetDry),
        5_i32,
        "moving GoodCountSlider should not mutate WetDry"
    );
    assert!(
        state.take_effects().persisted_options.is_none(),
        "custom-map sliders affect only the game being built and should not queue persisted options"
    );
}

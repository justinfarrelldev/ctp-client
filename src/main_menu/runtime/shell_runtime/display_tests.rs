//! Native descriptor clicks and profile/handoff effects without config I/O.
use super::{ShellRuntimeEffects, ShellRuntimeState, current_screen, screen_rect};
use crate::config::ctp2_options::{Ctp2DisplayMode, Ctp2Options};
use crate::main_menu::shell::{ShellAction, ShellScreenId, SinglePlayerShellModel};

/// Runtime initialized entirely from an in-memory preference snapshot.
fn runtime() -> ShellRuntimeState {
    ShellRuntimeState { model: SinglePlayerShellModel::with_persisted_options(&Ctp2Options::default()),
        pending_effects: ShellRuntimeEffects::default(), active_slider: None, active_listbox_scroll: None }
}

#[test]
fn display_mode_native_menu_clicks_emit_immediate_effects_and_launch_choices() {
    let mut state = runtime();
    state.model.apply_action(ShellAction::Navigate(ShellScreenId::Graphics));
    for (mode, name) in Ctp2DisplayMode::CHOICES {
        let screen = current_screen(&state.model);
        let control = screen.find_accessible(name).expect("source-styled native choice");
        let rect = screen_rect(&screen, control.rect());
        let _interaction = state.click_shell(rect.x + 5, rect.y + 5);
        let effects = state.take_effects();
        assert_eq!(effects.display_mode, Some(mode), "click emits a native transition before Close");
        assert_eq!(effects.persisted_options.expect("queued only, no files").graphics.display_mode, mode, "same persisted choice");
        assert_eq!(state.gameplay_graphics().display_mode, mode, "same-window gameplay launch inherits selection");
        assert_eq!(state.model.current(), ShellScreenId::Graphics, "choice does not navigate");
        assert_eq!(state.take_effects(), ShellRuntimeEffects::default(), "native effect consumed once");
    }
}

#[test]
fn camera_acceleration_return_preserves_other_preferences_and_next_launch() {
    let mut state=runtime();
    let before=state.model.options().to_persisted();
    state.update_camera_acceleration(true);
    let saved=state.take_effects().persisted_options.expect("queued memory-only store");
    let mut expected=before;expected.graphics.camera_acceleration=true;
    assert_eq!(saved,expected,"only the requested camera choice changes");
    assert!(state.gameplay_graphics().camera_acceleration,"next launch inherits camera preference");
    let reloaded=SinglePlayerShellModel::with_persisted_options(&saved);
    assert!(reloaded.options().to_persisted().graphics.camera_acceleration,"menu reconstruction must not reset the in-game-only option");
    state.update_camera_acceleration(true);
    assert!(state.take_effects().persisted_options.is_none(),"unchanged camera preference is not saved repeatedly");
}

#[test]
fn ui_scale_gameplay_return_persists_only_overlay_preference_and_survives_launch_snapshot() {
    let mut state=runtime();
    let before=state.model.options().to_persisted();
    let scale=crate::config::ctp2_options::ui_scale::UiScale::from_percent(175_u16).expect("bounded scale");
    state.update_ui_scale(scale);
    let saved=state.take_effects().persisted_options.expect("queued store only, no file writes");
    let mut expected=before;expected.graphics.ui_scale=scale;
    assert_eq!(saved,expected,"HUD preference cannot overwrite setup/audio/resolution/menu options");
    assert_eq!(state.gameplay_graphics().ui_scale,scale,"next gameplay launch retains scale");
    state.update_ui_scale(scale);
    assert!(state.take_effects().persisted_options.is_none(),"unchanged preference is not written repeatedly");
}

#[test]
fn display_mode_gameplay_return_merges_only_the_successful_preference() {
    let mut state = runtime();
    state.model.options_mut().set_numeric(crate::main_menu::shell::ShellOptionField::MusicVolume, 3_i32);
    let before = state.model.options().to_persisted();
    state.update_display_mode(Ctp2DisplayMode::Windowed);
    let saved = state.take_effects().persisted_options.expect("deferred profile effect");
    let mut expected = before; expected.graphics.display_mode = Ctp2DisplayMode::Windowed;
    assert_eq!(saved, expected, "gameplay return preserves all other current settings");
    assert!(state.take_effects().display_mode.is_none(), "same existing window needs no second transition");
    state.update_display_mode(Ctp2DisplayMode::Windowed);
    assert_eq!(state.take_effects(), ShellRuntimeEffects::default(), "unchanged return never writes again");
}

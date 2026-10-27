//! Launch handoff observes in-memory options without file writes or SDL setup.

use super::{ShellRuntimeEffects, ShellRuntimeState};
use crate::config::ctp2_options::Ctp2Options;
use crate::main_menu::shell::{ShellOptionField, SinglePlayerShellModel};

#[test]
fn in_game_music_return_updates_only_audio_and_queues_profile_once_without_writes() {
    let mut runtime = ShellRuntimeState {
        model: SinglePlayerShellModel::with_persisted_options(&Ctp2Options::default()),
        pending_effects: ShellRuntimeEffects::default(), active_slider: None, active_listbox_scroll: None,
    };
    let before = runtime.model.options().to_persisted();
    let mut audio = crate::gameplay::audio::options::AudioOptions { music: before.music.clone(), sound: before.sound.clone() };
    audio.music.music_enabled = false; audio.music.auto_repeat = true; audio.music.random_order = true;
    audio.music.selected_track = 7_usize; audio.sound.music_volume = 2_i32;
    runtime.update_audio(&audio);
    let saved = runtime.take_effects().persisted_options.expect("one deferred profile update, not a test write");
    assert_eq!(saved.music, audio.music, "returning menu must not restore stale music switches");
    assert_eq!(saved.sound, audio.sound, "returning menu retains live volume");
    assert_eq!(saved.graphics, before.graphics, "audio cannot overwrite graphics/setup");
    runtime.update_audio(&audio);
    assert_eq!(runtime.take_effects(), ShellRuntimeEffects::default(), "unchanged return does not persist repeatedly");
}

#[test]
fn gameplay_launch_preserves_current_unit_speed_and_animation_toggle() {
    let mut runtime = ShellRuntimeState {
        model: SinglePlayerShellModel::with_persisted_options(&Ctp2Options::default()),
        pending_effects: ShellRuntimeEffects::default(),
        active_slider: None,
        active_listbox_scroll: None,
    };
    assert!(
        runtime
            .model
            .options_mut()
            .set_numeric(ShellOptionField::UnitSpeed, 9),
        "speed change accepted"
    );
    assert!(
        runtime
            .model
            .options_mut()
            .toggle(ShellOptionField::UnitAnimation),
        "animation toggle accepted"
    );
    let graphics = runtime.gameplay_graphics();
    assert_eq!(
        graphics.unit_speed, 9_i32,
        "launch uses current speed, not constructor defaults"
    );
    assert!(
        !graphics.unit_animation.enabled(),
        "launch uses current animation preference"
    );
    assert_eq!(
        runtime.pending_effects,
        ShellRuntimeEffects::default(),
        "reading launch settings has no persistence side effect"
    );
}

//! Real native semantic audio journeys; no files written, mixer or service calls.
use super::tests::{key, ui};
use crate::gameplay::{model::GameState, runtime::{Camera, MovementInputState, handle_event}, server::ServerProjection, ui_model::{InGameUiModel, management::{ManagerIntent, ManagerKind}}};
use sdl2::{event::Event, keyboard::{Keycode, Mod}, mouse::MouseButton};

/// Native click derived exclusively from a source semantic control's bounds.
fn click(ui: &InGameUiModel, state: &GameState, id: &str) -> Event {
    let widget = ui.management.widgets(state).into_iter().find(|widget| widget.id == id).expect("source audio control");
    Event::MouseButtonDown { timestamp: 0_u32, window_id: 0_u32, which: 0_u32, mouse_btn: MouseButton::Left, clicks: 1_u8, x: widget.rect.x.saturating_add(2_i32), y: widget.rect.y.saturating_add(2_i32) }
}

#[test]
fn in_game_music_native_menu_toggles_track_return_and_volume_share_live_preferences() {
    let mut state = GameState::from_server_projection(&ServerProjection::default(), 1_u8, 1_u64);
    state.popups.clear();
    let before = state.clone();
    let mut ui = ui();
    let mut camera = Camera::centered_on_selected(&state);
    let mut movement = MovementInputState::default();
    let mut shortcut = key(Keycode::M);
    if let Event::KeyDown { ref mut keymod, .. } = shortcut { *keymod = Mod::LCTRLMOD; }
    handle_event(&shortcut, &mut state, &mut ui, &mut camera, &mut movement, None);
    assert_eq!(ui.management.view.as_ref().map(|view| view.kind), Some(ManagerKind::Music), "Ctrl+M opens Music, not Sound");
    for id in ["AutoRepeatSwitch", "RandomOrderSwitch", "MusicOnSwitch"] {
        let event = click(&ui, &state, id);
        handle_event(&event, &mut state, &mut ui, &mut camera, &mut movement, None);
    }
    assert!(ui.management.audio.music.auto_repeat && ui.management.audio.music.random_order, "repeat/order native controls update live state");
    assert!(!ui.management.audio.music.music_enabled, "Music Off is not a no-op");
    let picker_event = click(&ui, &state, "SelectTrackButton");
    handle_event(&picker_event, &mut state, &mut ui, &mut camera, &mut movement, None);
    assert_eq!(ui.management.view.as_ref().map(|view| view.kind), Some(ManagerKind::MusicTrack), "original nested track chooser");
    let row = ui.management.widgets(&state).into_iter().find(|widget| widget.intent == Some(ManagerIntent::Select("audio:track".to_owned(), "4".to_owned()))).expect("explicit fourth source track");
    let track_event = click(&ui, &state, &row.id);
    handle_event(&track_event, &mut state, &mut ui, &mut camera, &mut movement, None);
    assert_eq!(ui.management.audio_track, Some(4_usize), "one exact user-track event");
    assert!(!ui.management.audio.music.music_enabled, "track selection never enables disabled music");
    handle_event(&key(Keycode::ESCAPE), &mut state, &mut ui, &mut camera, &mut movement, None);
    assert_eq!(ui.management.view.as_ref().map(|view| view.kind), Some(ManagerKind::Music), "chooser returns to Music");
    handle_event(&key(Keycode::ESCAPE), &mut state, &mut ui, &mut camera, &mut movement, None);
    let sound = ui.activate_menu_label("Sound").expect("Sound semantic entry");
    super::super::apply_ui_action(sound, &mut state, &mut ui, &mut camera, &mut movement, None);
    let volume_event = click(&ui, &state, "MusicSlider");
    handle_event(&volume_event, &mut state, &mut ui, &mut camera, &mut movement, None);
    assert_eq!(ui.management.audio.sound.music_volume, 0_i32, "native pointer adjusts source volume");
    let owner = ui.management.widgets(&state).into_iter().find(|widget| widget.id == "MusicSlider").expect("source slider");
    let release = Event::MouseButtonUp { timestamp: 0_u32, window_id: 0_u32, which: 0_u32, mouse_btn: MouseButton::Left, clicks: 1_u8, x: owner.rect.x.saturating_add(i32::try_from(owner.rect.width).expect("source width")), y: owner.rect.y };
    handle_event(&release, &mut state, &mut ui, &mut camera, &mut movement, None);
    assert_eq!(ui.management.audio.sound.music_volume, 10_i32, "final pointer release is honored");
    handle_event(&key(Keycode::LEFT), &mut state, &mut ui, &mut camera, &mut movement, None);
    assert_eq!(ui.management.audio.sound.music_volume, 9_i32, "focused slider keyboard uses same preference");
    assert_eq!(state, before, "local settings never mutate authoritative gameplay");
}

#[test]
fn in_game_music_accessible_controls_reject_malformed_cross_popup_and_out_of_range_requests() {
    let state = GameState::from_server_projection(&ServerProjection::default(), 1_u8, 1_u64);
    let mut ui = ui();
    ui.management.open(ManagerKind::Sound, &state, None);
    for (key, value) in [("MusicSlider", "-1"), ("MusicSlider", "11"), ("MusicSlider", "NaN"), ("MusicOnSwitch", "false"), ("track", "4")] {
        let before = ui.management.audio.clone();
        assert!(!ui.management.apply_local(ManagerIntent::Select(format!("audio:{key}"), value.to_owned())), "reject invalid local audio request");
        assert_eq!(ui.management.audio, before, "invalid request has no effect");
    }
    for path in ["MusicSlider", "SFXSlider"] {
        assert!(ui.management.apply_local(ManagerIntent::Select(format!("audio:{path}"), "2".to_owned())), "accessible exact source slider");
    }
    assert_eq!(ui.management.audio.sound.music_volume, 2_i32, "accessible live music volume");
    assert_eq!(ui.management.audio.sound.sound_volume, 2_i32, "accessible live sound volume");
    assert!(!ui.management.apply_local(ManagerIntent::Select("audio:VoiceSlider".to_owned(), "2".to_owned())), "unsupported voice playback stays explicitly unavailable");
    assert_eq!(ui.management.audio.sound.voice_volume, 5_i32, "do not present an enabled no-op");
}

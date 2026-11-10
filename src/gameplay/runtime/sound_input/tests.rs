//! Received effects and semantic UI sounds, with no files, devices or services.
use super::*;
use crate::gameplay::server::ServerProjection;
use serde_json::json;

/// Owned received fixture: exact original type is intentionally not a render family.
pub(super) fn state(city: bool, moved: bool) -> GameState {
    let mut value = json!({"revision":7_i64,"turn":1_u32,"viewer_player_id":"me","players":[{"id":"me","nation_id":"ROME","color_index":0_u8}],"tiles":[{"id":"a","x":1_u16,"y":1_u16,"terrain":"TERRAIN_PLAINS"},{"id":"b","x":2_u16,"y":1_u16,"terrain":"TERRAIN_PLAINS"}],"units":[{"id":"u","owner_id":"me","type_id":"UNIT_ARCHER","tile_id":"a","movement":100_i16}],"cities":[]});
    if moved { value["units"][0_usize]["tile_id"] = json!("b"); }
    if city { value["cities"] = json!([{"id":"city","name":"Rome","owner_id":"me","tile_id":"a"}]); }
    let viewer: ServerProjection = serde_json::from_value(value).expect("received facts");
    let mut result = GameState::from_server_projection(&viewer, 1_u8, 1_u64);
    result.popups.clear();
    result
}

#[test]
fn gameplay_received_audio_is_exact_and_identical_receipts_do_not_replay() {
    let before = state(false, false);
    let after = state(true, true);
    let mut ui = InGameUiModel::default();
    received(&before, &after, &mut ui);
    assert!(ui.sound_requests.contains(&SoundRequest::Game(GameplaySound::Settle)), "received own city creation plays the real city effect");
    assert!(ui.sound_requests.contains(&SoundRequest::Unit("UNIT_ARCHER".to_owned(), UnitSound::Move)), "not the settler or warrior render-family fallback");
    let count = ui.sound_requests.len();
    received(&after, &after, &mut ui);
    assert_eq!(ui.sound_requests.len(), count, "duplicate receipt is silent");
    let mut hidden = after.clone();
    hidden.viewer.as_mut().expect("viewer").units.clear();
    hidden.units.clear();
    ui.sound_requests.clear();
    received(&after, &hidden, &mut ui);
    assert!(ui.sound_requests.is_empty(), "disappearing unit is not evidence of death/combat");
}

#[test]
fn gameplay_native_unit_click_uses_exact_settler_warrior_archer_selection_voice_once() {
    for id in ["UNIT_SETTLER", "UNIT_WARRIOR", "UNIT_ARCHER"] {
        let mut state = state(false, false);
        state.viewer.as_mut().expect("viewer").units[0_usize].type_id = id.to_owned();
        state.selected_unit = None;
        let mut ui = InGameUiModel::default();
        let mut camera = Camera::for_test_identity();
        let point = crate::gameplay::model::MapPoint::new(1_u16, 1_u16);
        camera.center_on(point);
        let (x, y) = camera.tile_click_center_to_screen(point);
        let mut movement = MovementInputState::default();
        for event in [Event::MouseButtonDown { timestamp:0_u32,window_id:0_u32,which:0_u32,mouse_btn:sdl2::mouse::MouseButton::Left,clicks:1_u8,x,y }, Event::MouseButtonUp { timestamp:0_u32,window_id:0_u32,which:0_u32,mouse_btn:sdl2::mouse::MouseButton::Left,clicks:1_u8,x,y }] {
            assert!(handle_event(&event, &mut state, &mut ui, &mut camera, &mut movement, None).is_none(), "native selection stays in game");
        }
        assert_eq!(ui.sound_requests, [SoundRequest::Unit(id.to_owned(), UnitSound::Select2)], "one real native selection, exact type, no duplicate on release");
    }
}

#[test]
fn repeated_native_settler_selection_can_say_how_about_here_without_replaying_duplicate_press_or_release() {
    let mut state=state(false,false);state.viewer.as_mut().expect("viewer").units[0_usize].type_id="UNIT_SETTLER".to_owned();let mut ui=InGameUiModel::default();let mut camera=Camera::for_test_identity();let point=crate::gameplay::model::MapPoint::new(1_u16,1_u16);camera.center_on(point);let (x,y)=camera.tile_click_center_to_screen(point);let mut movement=MovementInputState::default();
    let down=Event::MouseButtonDown {timestamp:0_u32,window_id:0_u32,which:0_u32,mouse_btn:sdl2::mouse::MouseButton::Left,clicks:1_u8,x,y};let up=Event::MouseButtonUp {timestamp:0_u32,window_id:0_u32,which:0_u32,mouse_btn:sdl2::mouse::MouseButton::Left,clicks:1_u8,x,y};
    for event in [&down,&up] {assert!(handle_event(event,&mut state,&mut ui,&mut camera,&mut movement,None).is_none(),"initial selection");}ui.sound_requests.clear();ui.sound_random=1_u32;
    for event in [&down,&down,&up] {assert!(handle_event(event,&mut state,&mut ui,&mut camera,&mut movement,None).is_none(),"same selected unit, genuine new gesture with duplicate press/release");}
    assert_eq!(ui.sound_requests,vec![SoundRequest::Unit("UNIT_SETTLER".to_owned(),UnitSound::Select2)],"a real repeated selection samples source Select2 instead of requiring a different selected ID; duplicates do not resample");assert!(ui.sound_requests[0_usize].voice(),"How about here uses original VOICE volume");let root=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2");let catalog=crate::gameplay::audio::UnitSoundCatalog::load(&root).expect("read-only exact unit assignments");let manifest=crate::gameplay::audio::SoundManifest::load_from_installation(&root).expect("read-only original sound table");assert_eq!(catalog.entry(&manifest,&ui.sound_requests[0_usize]),Some("GUV282.WAV"),"installed Settler alternate selection speech, not acknowledgement/fallback/idle spam");
}

#[test]
fn gameplay_semantic_manager_and_control_buttons_emit_original_click_without_world_changes() {
    let mut state = state(false, false);
    let before = state.clone();
    let mut ui = InGameUiModel::default();
    super::super::management_input::apply(crate::gameplay::ui_model::management::ManagerIntent::Open(crate::gameplay::ui_model::management::ManagerKind::Sound), &mut state, &mut ui, None);
    assert_eq!(ui.sound_requests, [SoundRequest::Game(GameplaySound::UiClick)], "semantic manager executes through same native click boundary");
    ui.sound_requests.clear();
    let mut camera = Camera::for_test_identity();
    let mut movement = MovementInputState::default();
    let outcome = super::super::controls::apply_intent(super::super::controls::ControlIntent::Tab(crate::gameplay::ui_model::ControlPanelTab::City), &mut state, &mut ui, &mut camera, &mut movement, None);
    assert!(outcome.is_none(), "local tab stays in game");
    assert_eq!(ui.sound_requests, [SoundRequest::Game(GameplaySound::UiClick)], "one click per executed control");
    assert_eq!(state, before, "effects never change authoritative facts");
}

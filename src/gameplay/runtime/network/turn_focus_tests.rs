//! Turn-camera regressions use native dispatch and inert channels, never files/services.
use super::{Network, Outcome, workers::Delivery};
use crate::gameplay::{
    model::{GameState, MapPoint, NetworkStatus, UnitId},
    runtime::{Camera, MovementInputState, RuntimeAuthority, authority::state_from_authority_projection, controls::{self, ControlIntent}, handle_event, sync},
    server::{ServerClient, ServerConfig, ServerGameplaySession, ServerProjection, envelope::PreparedCommand},
    ui_model::{ControlPanelTab, InGameAction, InGameUiModel},
};
use alloc::sync::Arc;
use core::sync::atomic::AtomicBool;
use sdl2::{event::Event, keyboard::{Keycode, Mod}};
use serde_json::json;
use std::sync::mpsc::{self, Receiver, SyncSender};

/// Complete production-shaped projection and observable, unstarted worker channels.
struct Harness {
    /// Server session owns no running transport.
    authority: RuntimeAuthority,
    /// Complete current render facts.
    state: GameState,
    /// Local native UI state.
    ui: InGameUiModel,
    /// Gesture state canceled on new-turn selection.
    movement: MovementInputState,
    /// Camera deliberately panned away and zoomed.
    camera: Camera,
    /// Captured immutable commands, never executed.
    jobs: Receiver<PreparedCommand>,
    /// Injected ordered transport outcomes.
    results: SyncSender<Outcome>,
}

/// Every disqualifying received stance/order and all first-move preference levels.
fn fixture() -> Harness {
    let viewer: ServerProjection = serde_json::from_value(json!({
        "revision":7_i64,"turn":1_u32,"viewer_player_id":"account-7",
        "players":[{"id":"account-7","color_index":0_u8},{"id":"account-9","color_index":1_u8}],
        "world":{"min_x":0_u16,"min_y":0_u16,"width":24_u16,"height":18_u16},
        "tiles":[{"id":"a","x":5_u16,"y":5_u16,"terrain":"TERRAIN_PLAINS"},{"id":"b","x":8_u16,"y":7_u16,"terrain":"TERRAIN_PLAINS"}],
        "units":[
            {"id":"old","owner_id":"account-7","tile_id":"a","fortified":true,"movement":100_i16},
            {"id":"sleep","owner_id":"account-7","tile_id":"a","asleep":true,"movement":100_i16},
            {"id":"cargo","owner_id":"account-7","tile_id":"a","transport_id":"transport","movement":100_i16},
            {"id":"spent","owner_id":"account-7","tile_id":"a","movement":0_i16},
            {"id":"foreign","owner_id":"account-9","tile_id":"a","movement":100_i16},
            {"id":"ordered","owner_id":"account-7","tile_id":"a","movement":100_i16},
            {"id":"listed","owner_id":"account-7","tile_id":"a","movement":100_i16},
            {"id":"army-member","owner_id":"account-7","tile_id":"a","army_id":"ordered-army","movement":100_i16},
            {"id":"partly-moved","owner_id":"account-7","tile_id":"a","movement":100_i16,"first_move":false},
            {"id":"unknown","owner_id":"account-7","tile_id":"a","movement":100_i16},
            {"id":"ready","owner_id":"account-7","tile_id":"b","movement":100_i16,"first_move":true}
        ],
        "movement_orders":[{"unit_id":"ordered"},{"unit_ids":["listed"]},{"army_id":"ordered-army"}],
        "legal_actions":[{"route":"pass","payload":{}}]
    })).expect("actual viewer stance/order contract");
    let (sender, jobs) = mpsc::sync_channel(1_usize);
    let (results, receiver) = mpsc::sync_channel(8_usize);
    let authority = RuntimeAuthority {
        io: Some(Network {jobs:sender,results:receiver,delivery:Arc::new(Delivery::new(7_i64,results.clone())),stop:Arc::new(AtomicBool::new(false))}),
        client:ServerClient::from_config(&ServerConfig {base_url:"http://127.0.0.1:1".to_owned(),required:true}).expect("unused endpoint"),
        session:ServerGameplaySession {roster:crate::gameplay::server::roster::PlayerRoster::default(),game_id:44_i64,session_id:71_i64,account_id:7_i64,projection:Some(viewer.clone())},
        empire_count:1_u8,seed:1_u64,
    };
    let mut state = state_from_authority_projection(&authority,&viewer);
    state.popups.clear();
    let mut camera = Camera::for_test_identity();
    camera.zoom_in();
    camera.center_on(MapPoint::new(12_u16,10_u16));
    Harness {authority,state,ui:InGameUiModel::default(),movement:MovementInputState::default(),camera,jobs,results}
}

/// Real keyboard shortcut or shared semantic button dispatcher.
fn pass(harness: &mut Harness, keyboard: bool) {
    let outcome = if keyboard {
        handle_event(&Event::KeyDown {timestamp:0_u32,window_id:0_u32,keycode:Some(Keycode::RETURN),scancode:None,keymod:Mod::NOMOD,repeat:false},&mut harness.state,&mut harness.ui,&mut harness.camera,&mut harness.movement,Some(&mut harness.authority))
    } else {
        controls::apply_intent(ControlIntent::Action(InGameAction::EndTurn),&mut harness.state,&mut harness.ui,&mut harness.camera,&mut harness.movement,Some(&mut harness.authority))
    };
    assert!(outcome.is_none(),"turn input stays in game");
}

#[test]
fn gameplay_end_turn_sound_uses_accepted_enqueue_once_not_pending_repeated_input() {
    for keyboard in [false, true] {
        let mut harness = fixture();
        pass(&mut harness, keyboard);
        assert_eq!(harness.ui.sound_requests.iter().filter(|request| **request == crate::gameplay::audio::SoundRequest::Game(crate::gameplay::audio::GameplaySound::EndTurn)).count(), 1_usize, "accepted end-turn key/button uses real sound");
        pass(&mut harness, keyboard);
        assert_eq!(harness.ui.sound_requests.iter().filter(|request| **request == crate::gameplay::audio::SoundRequest::Game(crate::gameplay::audio::GameplaySound::EndTurn)).count(), 1_usize, "blocked repeated input does not replay end-turn effect");
    }
}

#[test]
fn responsive_native_end_turn_uses_reanchored_semantic_bounds_and_same_immutable_request() {
    let mut screen=crate::gameplay::display::Scope::new((1920_u32,1080_u32));
    for percent in [25_u16,100_u16,175_u16,400_u16] {
    let mut harness=fixture();
    harness.ui.management.ui_scale=crate::config::ctp2_options::ui_scale::UiScale::from_percent(percent).expect("scale");screen.set_ui_scale(harness.ui.management.ui_scale);
    let before=harness.state.viewer.clone();
    let rect=crate::gameplay::runtime::layout::end_turn_button_rect();
    let physical=|value:i32|i32::try_from(i64::from(value).saturating_mul(i64::from(percent)).div_euclid(100_i64)).expect("scaled button point");
    let event=Event::MouseButtonDown {timestamp:0_u32,window_id:0_u32,which:0_u32,mouse_btn:sdl2::mouse::MouseButton::Left,clicks:1_u8,x:physical(rect.x.saturating_add(19_i32)),y:physical(rect.y.saturating_add(20_i32))};
    assert!(handle_event(&event,&mut harness.state,&mut harness.ui,&mut harness.camera,&mut harness.movement,Some(&mut harness.authority)).is_none(),"actual moved button stays in game");
    let command=harness.jobs.try_recv().expect("one authoritative pass, not a map click");
    assert_eq!(command.path,"/game/44/pass","same exact advertised closeout");
    assert_eq!(command.body["expected_revision"],7_i64,"current immutable revision");
    assert_eq!(harness.state.viewer,before,"reanchoring/scaling never executes a turn locally");
    }
}

/// Production frame drains an injected result without worker or service activity.
fn frame(harness: &mut Harness) {
    sync::frame(Some(&mut harness.authority),&mut harness.state,&mut harness.ui,&mut harness.camera,&mut harness.movement);
}

/// A complete projection, not local simulation of a turn.
fn next(harness: &Harness) -> ServerProjection {
    let mut viewer = harness.authority.session.projection.clone().expect("viewer");
    viewer.revision = viewer.revision.saturating_add(1_i64);
    viewer.turn = viewer.turn.saturating_add(1_u32);
    viewer
}

#[test]
fn turn_focus_submission_keeps_view_selection_and_zoom_until_received_new_turn() {
    for keyboard in [false,true] {
        for selected in [true,false] {
            let mut harness=fixture();
            if !selected {harness.state.selected_unit=None;}
            let camera=harness.camera;
            let selection=harness.state.selected_unit;
            pass(&mut harness,keyboard);
            assert_eq!(harness.camera,camera,"submitting End Turn must not center old unit/origin or reset zoom");
            assert_eq!(harness.state.selected_unit,selection,"pending input cannot select from stale movement facts");
            assert_eq!(harness.state.network,NetworkStatus::Pending,"real inert enqueue");
            let command=harness.jobs.try_recv().expect("one immutable pass");
            assert_eq!(command.path,"/game/44/pass","actual server pass route");
            assert_eq!(command.body["expected_revision"],7_i64,"displayed revision");
            assert_eq!(command.body["session_id"],71_i64,"exact session");
            assert!(harness.jobs.try_recv().is_err(),"no auto-order");
        }
    }
}

#[test]
fn turn_focus_new_turn_uses_next_eligible_received_unit_once_for_stream_and_receipt() {
    for receipt_first in [false,true] {
        let mut harness=fixture();
        let viewer=next(&harness);
        let width=harness.camera.tile_width();
        let expected=UnitId::from_server_id("ready");
        harness.ui.pointer=Some((400_i32,288_i32));
        harness.ui.hovered_tile=Some(MapPoint::new(12_u16,10_u16));
        harness.results.send(if receipt_first {Outcome::Receipt(Box::new(viewer.clone()))} else {Outcome::Snapshot(Box::new(viewer.clone()))}).expect("inert turn result");
        frame(&mut harness);
        assert_eq!(harness.state.selected_unit,Some(expected),"skip fortified/sentinel/cargo/spent/foreign and all retained-order memberships; prefer first mover");
        assert_eq!(harness.camera.screen_to_tile(400_i32,288_i32),Some(MapPoint::new(8_u16,7_u16)),"center actual next unit, not old unit/origin");
        assert_eq!(harness.camera.tile_width(),width,"preserve zoom");
        assert_eq!(harness.ui.hovered_tile,Some(MapPoint::new(8_u16,7_u16)),"stationary pointer follows the new camera, never a stale destination");
        assert_eq!(harness.movement.active_unit(),None,"new-turn selection cannot retain old movement activation");
        assert_eq!(harness.ui.active_tab,ControlPanelTab::Unit,"source selected-unit panel");
        harness.camera.pan_pixels(20_i32,10_i32);
        let camera=harness.camera;
        harness.results.send(Outcome::Receipt(Box::new(viewer))).expect("duplicate own receipt");
        frame(&mut harness);
        assert_eq!(harness.camera,camera,"same-turn receipt cannot center twice after a user pan");
        assert_eq!(harness.state.selected_unit,Some(expected),"no duplicate selection cycle");
        assert!(harness.jobs.try_recv().is_err(),"focus is local, never a gameplay command");
    }
}

#[test]
fn turn_focus_turn_boundary_motion_does_not_double_advance_past_first_eligible_unit() {
    let mut harness=fixture();
    let mut viewer=next(&harness);
    let mut another=viewer.units.last().expect("ready").clone();
    "another-ready".clone_into(&mut another.id);
    viewer.units.push(another);
    "b".clone_into(&mut viewer.units[0_usize].tile_id);
    harness.results.send(Outcome::Snapshot(Box::new(viewer))).expect("received turn and retained motion");
    frame(&mut harness);
    assert_eq!(harness.state.selected_unit,Some(UnitId::from_server_id("ready")),"turn-boundary retained motion must not trigger both movement and new-turn cycling");
}

#[test]
fn turn_focus_cycles_exact_identity_wraps_and_can_select_the_only_eligible_unit() {
    for current in [None,Some("ready"),Some("second-ready")] {
        let mut harness=fixture();
        let mut viewer=next(&harness);
        let mut another=viewer.units.last().expect("ready").clone();
        "second-ready".clone_into(&mut another.id);
        viewer.units.push(another.clone());
        harness.state.units.push(harness.state.units.last().expect("ready").clone());
        harness.state.units.last_mut().expect("new unit").id=UnitId::from_server_id(&another.id);
        harness.state.selected_unit=current.map(UnitId::from_server_id);
        harness.ui.active_tab=ControlPanelTab::City;
        harness.results.send(Outcome::Snapshot(Box::new(viewer))).expect("new turn");
        frame(&mut harness);
        let expected=if current==Some("ready") {"second-ready"} else {"ready"};
        assert_eq!(harness.state.selected_unit,Some(UnitId::from_server_id(expected)),"cycle after exact current ID, wrap, or begin from none");
        assert_eq!(harness.ui.active_tab,ControlPanelTab::Unit,"new unit drives panel");
        let mut sole=next(&harness);
        sole.units.retain(|unit|unit.id==expected);
        harness.results.send(Outcome::Receipt(Box::new(sole))).expect("next turn only one eligible");
        frame(&mut harness);
        assert_eq!(harness.state.selected_unit,Some(UnitId::from_server_id(expected)),"sole eligible unit remains useful on a new turn");
    }
}

#[test]
fn turn_focus_first_move_fallback_and_removed_current_use_only_received_eligibility() {
    for (removed,expected) in [(vec!["ready"],Some("unknown")),(vec!["ready","unknown"],Some("partly-moved")),(vec!["ready","unknown","partly-moved","old"],None)] {
        let mut harness=fixture();
        let mut viewer=next(&harness);
        viewer.units.retain(|unit|!removed.contains(&unit.id.as_str()));
        harness.results.send(Outcome::Receipt(Box::new(viewer))).expect("received eligible set");
        frame(&mut harness);
        assert_eq!(harness.state.selected_unit,expected.map(UnitId::from_server_id),"unknown first-move ranks before explicit moved, removed selection never revives");
    }
}

#[test]
fn turn_focus_blocked_or_unavailable_pass_never_changes_camera_or_enqueues() {
    for unavailable in [false,true] {
        let mut harness=fixture();
        if unavailable {harness.authority.session.projection.as_mut().expect("viewer").interface.legal_actions.clear();}
        else {harness.state.network=NetworkStatus::Pending;}
        let camera=harness.camera;
        pass(&mut harness,true);
        assert_eq!(harness.camera,camera,"no camera change on blocked/unavailable pass");
        assert!(harness.jobs.try_recv().is_err(),"blocked pass cannot enqueue");
    }
}

#[test]
fn turn_focus_no_eligible_unit_clears_selection_without_camera_origin_or_zoom_reset() {
    let mut harness=fixture();
    let mut viewer=next(&harness);
    viewer.units.retain(|unit| !["ready","unknown","partly-moved"].contains(&unit.id.as_str()));
    let camera=harness.camera;
    harness.results.send(Outcome::Receipt(Box::new(viewer))).expect("inert turn");
    frame(&mut harness);
    assert_eq!(harness.state.selected_unit,None,"no green unordered unit means no unit selection");
    assert_eq!(harness.camera,camera,"empty next-orders queue must leave view intact");
}

#[test]
fn turn_focus_same_turn_queued_rejected_failed_and_stale_results_never_recenter() {
    let mut harness=fixture();
    let mut queued=harness.authority.session.projection.clone().expect("viewer");
    queued.revision=8_i64;
    "queued".clone_into(&mut queued.interface.planning_status);
    let camera=harness.camera;
    let selected=harness.state.selected_unit;
    let stale=harness.authority.session.projection.clone().expect("old viewer");
    for outcome in [Outcome::Receipt(Box::new(queued)),Outcome::Failure("injected failure".to_owned()),Outcome::Rejected(crate::gameplay::server::rejection::Rejection::decode(422_u16,r#"{"code":"invalid_phase","message":"Unavailable"}"#)),Outcome::Snapshot(Box::new(stale))] {
        harness.results.send(outcome).expect("inert outcome");
        frame(&mut harness);
        assert_eq!(harness.camera,camera,"no received turn advancement, no camera navigation");
        assert_eq!(harness.state.selected_unit,selected,"no artificial next-order selection");
    }
}

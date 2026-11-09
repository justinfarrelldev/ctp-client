//! Original carrier/cargo interaction against inert, server-shaped projections.
/// Same source treaty approval captures exact cargo command once, including No/stale.
mod approval;
/// Explicit selected/all multi-cargo intent, receipt-serialized through inert IO.
mod batch_tests;
/// Cancellation, hostile approval, exact native target and malformed-scope cases.
mod negatives;
/// Independent source backdrop/icon/bevel/tick native framebuffer checks.
mod pixels;
/// Versioned whole-army/adjacent boarding through native map and semantic input.
mod army_boarding;
/// Native shore-directed carrier gestures share exact selected/all unload delivery.
mod shore;
use super::{Harness, fixture, key};
use crate::gameplay::{
    model::GameState,
    runtime::controls::{self, ControlIntent},
    ui_model::ControlPanelTab,
};
use crate::gameplay::{
    model::{MapPoint, NetworkStatus, UnitId},
    runtime::{Camera, events, management_input, network::Outcome, sync},
    ui_model::{combat::needs_confirmation, management::ManagerIntent, transport},
};
use sdl2::keyboard::Keycode;
use serde_json::json;
use std::sync::mpsc::TryRecvError;

/// Source Orders.txt `ORDER_UNLOAD` uses slot10 and the selected transport. The
/// server offers exact carried-unit/tile bodies, not the carrier as `unit_id`.
#[test]
fn selected_carrier_exposes_original_unload_order_for_its_received_cargo() {
    let harness = loaded_fixture();
    assert_eq!(
        controls::intent_for_label(&harness.state, ControlPanelTab::Unit, "Unload"),
        Some(ControlIntent::SelectedOrder("disembark")),
        "slot10 must expose the original transport order rather than Unavailable Order"
    );
}

/// Source SingleSelect.Icon has an image-map callback when cargo is nonempty;
/// viewing cargo must not require selecting an off-map fabricated cargo actor.
#[test]
fn loaded_carrier_portrait_exposes_semantic_original_cargo_inspection() {
    let harness = loaded_fixture();
    let controls = harness
        .ui
        .management
        .panel_widgets(&harness.state, &harness.ui);
    assert!(
        controls.iter().any(
            |widget| widget.id == "UnitSelectionDisplay.SingleSelect.Icon"
                && widget.intent.is_some()
        ),
        "original TransportImageCallback must be reachable by native and accessible portrait activation"
    );
    assert_eq!(
        harness.state.units.len(),
        1_usize,
        "loaded unit stays in the received viewer, not an invented map position"
    );
    assert_eq!(
        harness.state.viewer.as_ref().expect("viewer").units.len(),
        2_usize,
        "cargo metadata remains available for the panel"
    );
}

/// Source static image callback and cargo switches remain keyboard-accessible;
/// the native Space path must use the same exact descriptor as semantic activation.
#[test]
fn native_space_opens_the_original_cargo_panel_and_toggles_exact_passenger() {
    let mut harness = loaded_fixture();
    let mut camera = Camera::centered_on_selected(&harness.state);
    harness.ui.management.focused = Some("UnitSelectionDisplay.SingleSelect.Icon".to_owned());
    events::dispatch_event(
        &key(Keycode::SPACE),
        &mut harness.state,
        &mut harness.ui,
        &mut camera,
        &mut harness.movement,
        Some(&mut harness.authority),
    );
    assert!(
        transport::visible(&harness.state, &harness.ui),
        "Space must execute the source portrait callback, not disappear into map input"
    );
    harness.ui.management.focused = Some("UnitSelectionDisplay.TransportSelect.Cargo0".to_owned());
    events::dispatch_event(
        &key(Keycode::SPACE),
        &mut harness.state,
        &mut harness.ui,
        &mut camera,
        &mut harness.movement,
        Some(&mut harness.authority),
    );
    assert!(
        harness
            .ui
            .management
            .panel_widgets(&harness.state, &harness.ui)
            .iter()
            .any(
                |widget| widget.id == "UnitSelectionDisplay.TransportSelect.Cargo0"
                    && widget.selected
            ),
        "one exact original cargo switch is ON"
    );
    assert_eq!(
        harness.jobs.as_ref().expect("inert jobs").try_recv(),
        Err(TryRecvError::Empty),
        "inspection/switches send no orders"
    );
}

/// `ArmyData::FinishUnloadOrder` queues `MOVE_TO`, whose foreign-city chain reaches
/// `VerifyAttack`. A single disembark can capture a foreign city/start war server-side.
#[test]
fn foreign_city_disembark_requires_the_same_explicit_treaty_approval_as_movement() {
    let mut harness = loaded_fixture();
    let mut projection = harness.state.viewer.as_ref().expect("viewer").clone();
    projection.cities.push(serde_json::from_value(json!({"id":"foreign-city","owner_id":"other","tile_id":"shore","name":"Foreign port","population":1_u32})).expect("visible foreign city"));
    harness.state = GameState::from_server_projection(&projection, 1_u8, 1_u64);
    assert!(
        transport::begin_unload(&harness.state, &mut harness.ui),
        "exact current own cargo capture"
    );
    let command = transport::choose(&harness.state, &mut harness.ui, MapPoint::new(2_u16, 1_u16))
        .expect("received exact target");
    assert!(
        needs_confirmation(&harness.state, &command),
        "unloading must not bypass source VerifyAttack/peace-breaking approval"
    );
}

/// Supplied boarding/final unloading receipts are the only membership mutation.
#[test]
fn complete_board_and_single_cargo_unload_deliver_exact_envelopes_and_receipts() {
    let mut harness = loaded_fixture();
    let loaded = harness
        .authority
        .session
        .projection
        .clone()
        .expect("loaded source");
    let mut start = loaded.clone();
    start.units[1_usize].tile_id = "port".to_owned();
    start.units[1_usize]
        .facts
        .as_object_mut()
        .expect("facts")
        .remove("transport_id");
    start.interface.legal_actions=vec![serde_json::from_value(json!({"route":"embark","entity_id":"cargo","target_id":"carrier","payload":{"unit_id":"cargo","transport_id":"carrier"},"fields":["unit_id","transport_id"]})).expect("published same-tile boarding")];
    harness.state = GameState::from_server_projection(&start, 1_u8, 1_u64);
    harness.state.popups.clear();
    harness.authority.session.projection = Some(start);
    assert!(
        harness.state.select_unit(UnitId::from_server_id("cargo")),
        "explicit passenger"
    );
    let mut camera = Camera::centered_on_selected(&harness.state);
    let before = harness.state.viewer.clone();
    controls::apply_intent(
        ControlIntent::SelectedOrder("embark"),
        &mut harness.state,
        &mut harness.ui,
        &mut camera,
        &mut harness.movement,
        Some(&mut harness.authority),
    );
    assert_eq!(harness.state.network, NetworkStatus::Pending, "queued once");
    assert_eq!(harness.state.viewer, before, "not optimistically embarked");
    assert_eq!(
        harness.state.units.len(),
        2_usize,
        "passenger remains until receipt"
    );
    capture(
        &harness,
        "embark",
        7_i64,
        json!({"unit_id":"cargo","transport_id":"carrier"}),
    );
    let mut loaded_receipt = loaded;
    loaded_receipt.revision = 8_i64;
    harness.ui.sound_requests.clear();
    sync::apply(
        &mut harness.authority,
        &mut harness.state,
        &mut harness.ui,
        &mut harness.movement,
        Outcome::Receipt(Box::new(loaded_receipt.clone())),
    );
    assert_eq!(
        harness.state.units.len(),
        1_usize,
        "receipt removes carried actor from map only"
    );
    assert_transfer_cue(&harness, crate::gameplay::audio::UnitSound::Load);
    unload_to_received_shore(harness, loaded_receipt);
}
/// Continue the same actual bounded channel with an explicit native unload intent.
fn unload_to_received_shore(
    mut harness: Harness,
    loaded_receipt: crate::gameplay::server::ServerProjection,
) {
    let mut camera = Camera::centered_on_selected(&harness.state);
    assert!(
        harness.state.select_unit(UnitId::from_server_id("carrier")),
        "explicit transport"
    );
    events::dispatch_event(
        &key(Keycode::U),
        &mut harness.state,
        &mut harness.ui,
        &mut camera,
        &mut harness.movement,
        Some(&mut harness.authority),
    );
    assert!(
        harness.ui.management.transport.targeting(),
        "original U enters the map target mode without a wizard"
    );
    let command = transport::choose(&harness.state, &mut harness.ui, MapPoint::new(2_u16, 1_u16))
        .expect("explicit offered shore");
    let before = harness.state.viewer.clone();
    management_input::apply(
        ManagerIntent::Submit(command),
        &mut harness.state,
        &mut harness.ui,
        Some(&mut harness.authority),
    );
    capture(
        &harness,
        "disembark",
        8_i64,
        json!({"unit_id":"cargo","tile_id":"shore"}),
    );
    assert_eq!(harness.state.viewer, before, "pending isn't unloading");
    assert_eq!(
        harness.state.units.len(),
        1_usize,
        "no speculative shore defender"
    );
    let mut unloaded = loaded_receipt;
    unloaded.revision = 9_i64;
    unloaded.units[1_usize].tile_id = "shore".to_owned();
    unloaded.units[1_usize]
        .facts
        .as_object_mut()
        .expect("facts")
        .remove("transport_id");
    unloaded.units[1_usize].facts["movement"] = json!(0_i16);
    unloaded.units[1_usize]
        .facts
        .as_object_mut()
        .expect("facts")
        .remove("first_move");
    unloaded.interface.legal_actions.clear();
    harness.ui.sound_requests.clear();
    sync::apply(
        &mut harness.authority,
        &mut harness.state,
        &mut harness.ui,
        &mut harness.movement,
        Outcome::Receipt(Box::new(unloaded)),
    );
    assert_eq!(
        harness.state.units.len(),
        2_usize,
        "only received actor returns to shore"
    );
    assert_transfer_cue(&harness, crate::gameplay::audio::UnitSound::Unload);
    assert_eq!(
        harness
            .state
            .units
            .iter()
            .find(|unit| unit.id == UnitId::from_server_id("cargo"))
            .map(|unit| unit.position),
        Some(MapPoint::new(2_u16, 1_u16)),
        "exact received destination, not the transport's tile"
    );
    assert!(
        !transport::visible(&harness.state, &harness.ui)
            && !harness.ui.management.transport.targeting(),
        "last cargo receipt retires stale inspection and targets"
    );
    assert_eq!(
        harness.jobs.as_ref().expect("inert jobs").try_recv(),
        Err(TryRecvError::Empty),
        "receipts do not replay transfer"
    );
}
/// Boarding is ship `SoundLoad`, not a walking passenger Move/acknowledge cue.
fn assert_transfer_cue(harness: &Harness, cue: crate::gameplay::audio::UnitSound) {
    use crate::gameplay::audio::{SoundRequest, UnitSound};
    assert_eq!(
        harness
            .ui
            .sound_requests
            .iter()
            .filter(|request| **request == SoundRequest::Unit("UNIT_LONGSHIP".to_owned(), cue))
            .count(),
        1_usize,
        "one source carrier transfer sound only on the actual receipt"
    );
    let forbidden = [
        SoundRequest::Unit("UNIT_WARRIOR".to_owned(), UnitSound::Move),
        SoundRequest::Unit("UNIT_WARRIOR".to_owned(), UnitSound::Acknowledge),
    ];
    assert!(
        !harness
            .ui
            .sound_requests
            .iter()
            .any(|request| forbidden.contains(request)),
        "empty tile_id transitions are not passenger footsteps/movement acknowledgement"
    );
}
/// Literal production envelope from the inert bounded sender, never a socket.
fn capture(harness: &Harness, route: &str, revision: i64, mut payload: serde_json::Value) {
    let command = harness
        .jobs
        .as_ref()
        .expect("inert jobs")
        .try_recv()
        .expect("one prepared command");
    assert_eq!(
        command.path,
        format!("/game/44/{route}"),
        "registered HTTP path"
    );
    let key = command.body["idempotency_key"]
        .as_str()
        .expect("immutable key");
    assert!(!key.is_empty(), "nonempty retry identity");
    let object = payload.as_object_mut().expect("body");
    object.insert("expected_revision".to_owned(), json!(revision));
    object.insert("session_id".to_owned(), json!(71_i64));
    object.insert("idempotency_key".to_owned(), json!(key));
    object.insert("command_id".to_owned(), json!(format!("ctp-client-{key}")));
    assert_eq!(
        command.body, payload,
        "exact full closed envelope, passenger not carrier in disembark body"
    );
}

/// Stock two-capacity Longship (Coracle is one), own city/passenger and one exact
/// affordable adjacent unload target; no altered original unit rules.
/// No workers/sockets/storage; same real bounded command channel as other journeys.
fn loaded_fixture() -> Harness {
    let mut harness = fixture();
    let projection=serde_json::from_value(json!({
        "revision":7_i64,"turn":1_u32,"viewer_player_id":"me","players":[{"id":"me","color_index":0_u8}],"contract":{"version":2_u32},
        "tiles":[{"id":"port","x":1_i32,"y":1_i32,"terrain":"TERRAIN_PLAINS","owner_id":"me"},{"id":"shore","x":2_i32,"y":1_i32,"terrain":"TERRAIN_PLAINS","planning":{"accessible":true,"cost":100_i32}}],
        "cities":[{"id":"city","owner_id":"me","tile_id":"port","name":"Port","population":1_u32}],
        "units":[{"id":"carrier","owner_id":"me","type_id":"UNIT_LONGSHIP","tile_id":"port","domain":"sea","size":"Large","cargo_capacity":2_i32,"cargo_domains":["land"],"cargo_classes":["MedLand","SmallLand"],"health":10_i16,"max_health":10_i16,"movement":100_i16,"max_movement":300_i16},
                 {"id":"cargo","owner_id":"me","type_id":"UNIT_WARRIOR","tile_id":"","transport_id":"carrier","domain":"land","size":"Small","health":10_i16,"max_health":10_i16,"movement":100_i16,"max_movement":100_i16,"first_move":true}],
        "legal_actions":[{"route":"disembark","entity_id":"cargo","target_id":"shore","payload":{"unit_id":"cargo","tile_id":"shore"},"fields":["unit_id","tile_id"]}]
    })).expect("current visibility/disembark schema");
    harness.state = GameState::from_server_projection(&projection, 1_u8, 1_u64);
    harness.state.popups.clear();
    harness.authority.session.projection = Some(projection);
    harness.ui.management.view = None;
    harness.ui.active_tab = ControlPanelTab::Unit;
    harness
}

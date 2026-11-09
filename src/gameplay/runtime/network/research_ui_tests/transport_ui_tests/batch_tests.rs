//! Source all/selected cargo delivery without optimistic or fabricated atomicity.
/// Whole selected/all intention has one exact native treaty approval, not one unit.
mod approval;
/// Current source selection and closed co-located boarding contract journey.
mod boarding;
use super::{Harness, capture, key, loaded_fixture};
use crate::gameplay::{
    model::{GameState, MapPoint, NetworkStatus},
    runtime::{Camera, events, network::Outcome, sync},
    server::ServerProjection,
};
use sdl2::{event::Event, keyboard::Keycode, mouse::MouseButton};
use serde_json::json;
use std::sync::mpsc::TryRecvError;

/// Original no switches means all cargo. One accepted order remains in flight;
/// a stream alone is NOT its ACK or permission to prepare the next envelope.
#[test]
fn native_all_cargo_unload_serializes_exact_ids_only_after_own_receipts() {
    let mut harness = two_cargo();
    let before = harness.state.viewer.clone();
    let mut camera = begin(&mut harness);
    assert_eq!(
        harness.state.network,
        NetworkStatus::Pending,
        "one exact order, no fake group endpoint"
    );
    assert_eq!(
        harness.state.viewer, before,
        "intent never changes membership"
    );
    capture(
        &harness,
        "disembark",
        7_i64,
        json!({"unit_id":"cargo","tile_id":"shore"}),
    );
    let first = receipt(&harness, "cargo", 8_i64);
    sync::apply(
        &mut harness.authority,
        &mut harness.state,
        &mut harness.ui,
        &mut harness.movement,
        Outcome::Snapshot(Box::new(first.clone())),
    );
    sync::frame(
        Some(&mut harness.authority),
        &mut harness.state,
        &mut harness.ui,
        &mut camera,
        &mut harness.movement,
    );
    assert_eq!(
        harness.jobs.as_ref().expect("inert jobs").try_recv(),
        Err(TryRecvError::Empty),
        "newer stream cannot advance unsent cargo"
    );
    sync::apply(
        &mut harness.authority,
        &mut harness.state,
        &mut harness.ui,
        &mut harness.movement,
        Outcome::Receipt(Box::new(first)),
    );
    sync::frame(
        Some(&mut harness.authority),
        &mut harness.state,
        &mut harness.ui,
        &mut camera,
        &mut harness.movement,
    );
    capture(
        &harness,
        "disembark",
        8_i64,
        json!({"unit_id":"second","tile_id":"shore"}),
    );
    assert_eq!(
        harness.state.units.len(),
        2_usize,
        "only first supplied landed actor is on map"
    );
    let final_receipt = receipt(&harness, "second", 9_i64);
    sync::apply(
        &mut harness.authority,
        &mut harness.state,
        &mut harness.ui,
        &mut harness.movement,
        Outcome::Receipt(Box::new(final_receipt)),
    );
    sync::frame(
        Some(&mut harness.authority),
        &mut harness.state,
        &mut harness.ui,
        &mut camera,
        &mut harness.movement,
    );
    assert_eq!(
        harness.state.units.len(),
        3_usize,
        "both exact supplied passengers landed only via their receipts"
    );
    assert_eq!(
        harness.jobs.as_ref().expect("jobs").try_recv(),
        Err(TryRecvError::Empty),
        "no replay or unrelated cargo after completed intent"
    );
}
/// A same-ID target moving to another coordinate is not the user's chosen cell.
#[test]
fn remaining_cargo_does_not_follow_relocated_destination_even_with_a_new_offer() {
    let mut harness = two_cargo();
    let mut camera = begin(&mut harness);
    capture(
        &harness,
        "disembark",
        7_i64,
        json!({"unit_id":"cargo","tile_id":"shore"}),
    );
    let mut first = receipt(&harness, "cargo", 8_i64);
    first
        .tiles
        .iter_mut()
        .find(|tile| tile.id == "shore")
        .expect("target")
        .x = 3_u16;
    sync::apply(
        &mut harness.authority,
        &mut harness.state,
        &mut harness.ui,
        &mut harness.movement,
        Outcome::Receipt(Box::new(first)),
    );
    sync::frame(
        Some(&mut harness.authority),
        &mut harness.state,
        &mut harness.ui,
        &mut camera,
        &mut harness.movement,
    );
    no_command(
        &harness,
        "same opaque tile ID cannot silently relocate the remainder",
    );
}
/// Explicit planning ACKs may queue each exact unsent order without faking landing.
#[test]
fn multi_cargo_queued_planning_receipts_never_create_landed_units() {
    let mut harness = two_cargo();
    let mut camera = begin(&mut harness);
    capture(
        &harness,
        "disembark",
        7_i64,
        json!({"unit_id":"cargo","tile_id":"shore"}),
    );
    let mut queued = harness
        .authority
        .session
        .projection
        .clone()
        .expect("source");
    queued.revision = 8_i64;
    queued.interface.planning_status = "queued".to_owned();
    sync::apply(
        &mut harness.authority,
        &mut harness.state,
        &mut harness.ui,
        &mut harness.movement,
        Outcome::Receipt(Box::new(queued.clone())),
    );
    sync::frame(
        Some(&mut harness.authority),
        &mut harness.state,
        &mut harness.ui,
        &mut camera,
        &mut harness.movement,
    );
    capture(
        &harness,
        "disembark",
        8_i64,
        json!({"unit_id":"second","tile_id":"shore"}),
    );
    queued.revision = 9_i64;
    sync::apply(
        &mut harness.authority,
        &mut harness.state,
        &mut harness.ui,
        &mut harness.movement,
        Outcome::Receipt(Box::new(queued)),
    );
    sync::frame(
        Some(&mut harness.authority),
        &mut harness.state,
        &mut harness.ui,
        &mut camera,
        &mut harness.movement,
    );
    assert_eq!(
        harness.state.units.len(),
        1_usize,
        "accepted planning is still two carried passengers"
    );
    assert!(
        !harness.ui.management.transport_transfers.is_active(),
        "two accepted choices finish the local intention, not canonical simulation"
    );
    no_command(&harness, "no planning replay");
}
/// Accepted first subcommand is never rolled back; unsent remainder is canceled.
#[test]
fn multi_cargo_failure_escape_and_source_scope_changes_cancel_only_unsent_work() {
    for case in 0_u8..10_u8 {
        let mut harness = two_cargo();
        let mut camera = begin(&mut harness);
        capture(
            &harness,
            "disembark",
            7_i64,
            json!({"unit_id":"cargo","tile_id":"shore"}),
        );
        if case == 0_u8 {
            events::dispatch_event(
                &key(Keycode::ESCAPE),
                &mut harness.state,
                &mut harness.ui,
                &mut camera,
                &mut harness.movement,
                Some(&mut harness.authority),
            );
        }
        if case == 1_u8 {
            sync::apply(
                &mut harness.authority,
                &mut harness.state,
                &mut harness.ui,
                &mut harness.movement,
                Outcome::Failure("injected offline".to_owned()),
            );
        }
        let mut first = receipt(&harness, "cargo", 8_i64);
        match case {
            2_u8 => first.turn = 2_u32,
            3_u8 => first.units[2_usize].owner_id = "foreign".to_owned(),
            4_u8 => first.units[0_usize].tile_id = "shore".to_owned(),
            5_u8 => first.units[2_usize].facts["transport_id"] = json!("another-ship"),
            6_u8 => harness.authority.session.session_id = 72_i64,
            7_u8 => first.interface.legal_actions.clear(),
            8_u8 => {
                for id in ["ambiguous-a", "ambiguous-b"] {
                    first.cities.push(serde_json::from_value(json!({"id":id,"tile_id":"shore","owner_id":"other","name":"Ambiguous foreign target","population":1_u8})).expect("adversarial duplicate city projection"));
                }
            }
            9_u8 => first.interface.rules = Some(json!({"content_hash":"changed-rules-pin"}).into()),
            _ => {}
        }
        sync::apply(
            &mut harness.authority,
            &mut harness.state,
            &mut harness.ui,
            &mut harness.movement,
            Outcome::Receipt(Box::new(first)),
        );
        sync::frame(
            Some(&mut harness.authority),
            &mut harness.state,
            &mut harness.ui,
            &mut camera,
            &mut harness.movement,
        );
        no_command(
            &harness,
            &format!("remaining original cargo not automatically retargeted after case{case}"),
        );
        assert!(
            harness
                .state
                .units
                .iter()
                .any(|unit| unit.position == MapPoint::new(2_u16, 1_u16)),
            "actual first receipt remains visible, not optimistic rollback"
        );
    }
}
/// A successful response with neither a landed passenger nor explicit accepted
/// planning cannot authorize the remainder, even if it carries a newer revision.
#[test]
fn multi_cargo_unconfirmed_or_old_own_receipt_stops_without_fabricating_landing() {
    for revision in [7_i64, 8_i64] {
        let mut harness = two_cargo();
        let mut camera = begin(&mut harness);
        capture(
            &harness,
            "disembark",
            7_i64,
            json!({"unit_id":"cargo","tile_id":"shore"}),
        );
        let mut missing = harness
            .authority
            .session
            .projection
            .clone()
            .expect("source");
        missing.revision = revision;
        sync::apply(
            &mut harness.authority,
            &mut harness.state,
            &mut harness.ui,
            &mut harness.movement,
            Outcome::Receipt(Box::new(missing)),
        );
        sync::frame(
            Some(&mut harness.authority),
            &mut harness.state,
            &mut harness.ui,
            &mut camera,
            &mut harness.movement,
        );
        no_command(
            &harness,
            "no exact first outcome, no replay or second-passenger guess",
        );
        assert_eq!(
            harness.state.units.len(),
            1_usize,
            "unknown/old result is never a locally fabricated landing"
        );
        assert!(
            !harness.ui.management.transport_transfers.is_active(),
            "unsent remainder canceled"
        );
    }
}
/// Every selected passenger must share the chosen target; no partial first match.
#[test]
fn multi_cargo_requires_common_destination_and_respects_explicit_noncontiguous_subset() {
    let mut harness = two_cargo();
    let mut projection = harness.state.viewer.clone().expect("source");
    projection.tiles.push(serde_json::from_value(json!({"id":"other-shore","x":1_u16,"y":2_u16,"terrain":"TERRAIN_PLAINS","planning":{"accessible":true,"cost":100_i32}})).expect("another legal adjacent shore"));
    projection.interface.legal_actions[1_usize].target_id = "other-shore".to_owned();
    projection.interface.legal_actions[1_usize].payload["tile_id"] = json!("other-shore");
    replace(&mut harness, projection);
    let _camera = begin(&mut harness);
    no_command(
        &harness,
        "disjoint destinations do not truncate to first passenger",
    );
    assert!(
        harness.ui.management.transport.targeting(),
        "invalid common target stays pending rather than moving ship"
    );
}
/// Selected slots0/2 cannot silently become slots0/1 as their indices reconcile.
#[test]
fn multi_cargo_explicit_noncontiguous_subset_keeps_exact_unselected_middle_unit() {
    let mut harness = two_cargo();
    let mut projection = harness.state.viewer.clone().expect("source");
    projection.units[0_usize].type_id = "UNIT_CARRACK".to_owned();
    projection.units[0_usize].facts["cargo_capacity"] = json!(3_u8);
    projection.units[0_usize].facts["max_movement"] = json!(400_i16);
    let mut third = projection.units[1_usize].clone();
    third.id = "third".to_owned();
    projection.units.push(third);
    let mut offer = projection.interface.legal_actions[0_usize].clone();
    offer.entity_id = "third".to_owned();
    offer.payload["unit_id"] = json!("third");
    projection.interface.legal_actions.push(offer);
    replace(&mut harness, projection);
    assert!(
        crate::gameplay::ui_model::transport::apply(
            &harness.state,
            &mut harness.ui,
            crate::gameplay::ui_model::transport::Action::Inspect
        ),
        "source cargo body"
    );
    for id in ["cargo", "third"] {
        assert!(
            crate::gameplay::ui_model::transport::apply(
                &harness.state,
                &mut harness.ui,
                crate::gameplay::ui_model::transport::Action::Toggle(id.to_owned())
            ),
            "explicit selected source switch"
        );
    }
    let mut camera = begin(&mut harness);
    capture(
        &harness,
        "disembark",
        7_i64,
        json!({"unit_id":"cargo","tile_id":"shore"}),
    );
    let first = receipt(&harness, "cargo", 8_i64);
    sync::apply(
        &mut harness.authority,
        &mut harness.state,
        &mut harness.ui,
        &mut harness.movement,
        Outcome::Receipt(Box::new(first)),
    );
    sync::frame(
        Some(&mut harness.authority),
        &mut harness.state,
        &mut harness.ui,
        &mut camera,
        &mut harness.movement,
    );
    capture(
        &harness,
        "disembark",
        8_i64,
        json!({"unit_id":"third","tile_id":"shore"}),
    );
    no_command(&harness, "unselected middle passenger is not guessed");
}
/// Original U then semantic ground-cell hit through the actual native dispatcher.
fn begin(harness: &mut Harness) -> Camera {
    let mut camera = Camera::centered_on_selected(&harness.state);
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
        "source selected/all cargo target mode, never a fabricated single passenger"
    );
    let (x, y) = camera.tile_click_center_to_screen(MapPoint::new(2_u16, 1_u16));
    events::dispatch_event(
        &Event::MouseButtonDown {
            timestamp: 0_u32,
            window_id: 0_u32,
            which: 0_u32,
            mouse_btn: MouseButton::Left,
            clicks: 1_u8,
            x,
            y,
        },
        &mut harness.state,
        &mut harness.ui,
        &mut camera,
        &mut harness.movement,
        Some(&mut harness.authority),
    );
    camera
}
/// Supplied data publication, not a local engine or a real service call.
fn replace(harness: &mut Harness, projection: ServerProjection) {
    harness.state = GameState::from_server_projection(&projection, 1_u8, 1_u64);
    harness.state.popups.clear();
    harness.authority.session.projection = Some(projection);
}
/// Observe the actual bounded sender without starting any worker or socket.
fn no_command(harness: &Harness, reason: &str) {
    assert_eq!(
        harness.jobs.as_ref().expect("inert jobs").try_recv(),
        Err(TryRecvError::Empty),
        "{reason}"
    );
}
/// Actual stock Longship can carry2; records remain independent server identities.
fn two_cargo() -> Harness {
    let mut harness = loaded_fixture();
    let mut projection = harness.state.viewer.clone().expect("current viewer");
    let mut second = projection.units[1_usize].clone();
    second.id = "second".to_owned();
    projection.units.push(second);
    let mut offer = projection.interface.legal_actions[0_usize].clone();
    offer.entity_id = "second".to_owned();
    offer.payload["unit_id"] = json!("second");
    projection.interface.legal_actions.push(offer);
    harness.state = GameState::from_server_projection(&projection, 1_u8, 1_u64);
    harness.state.popups.clear();
    harness.authority.session.projection = Some(projection);
    harness
}
/// Supplied engine disembark receipt, not a client-side transition implementation.
fn receipt(harness: &Harness, id: &str, revision: i64) -> ServerProjection {
    let mut projection = harness
        .authority
        .session
        .projection
        .clone()
        .expect("received source");
    projection.revision = revision;
    let unit = projection
        .units
        .iter_mut()
        .find(|unit| unit.id == id)
        .expect("specific supplied actor");
    unit.tile_id = "shore".to_owned();
    unit.facts
        .as_object_mut()
        .expect("facts")
        .remove("transport_id");
    unit.facts["movement"] = json!(0_i16);
    unit.facts
        .as_object_mut()
        .expect("facts")
        .remove("first_move");
    projection
        .interface
        .legal_actions
        .retain(|action| action.entity_id != id);
    projection
}

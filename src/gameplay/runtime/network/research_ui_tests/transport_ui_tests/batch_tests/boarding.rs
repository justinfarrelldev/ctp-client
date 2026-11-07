//! Fileless current-server boarding audit, not an invented atomic/group endpoint.
use super::{Camera, Harness, Outcome, begin, capture, no_command, receipt, sync, two_cargo};
use crate::gameplay::{
    model::{GameState, NetworkStatus, UnitId},
    runtime::controls::{self, ControlIntent},
    server::{ServerProjection, interface::LegalAction},
    ui_model::{ControlPanelTab, stack, transport},
};
use serde_json::json;

/* Released ctp2_source/ctp2_code/ui/interface/UnitControlPanel.cpp::
 * {NextUnitButtonActionCallback,MultiButtonActionCallback,GiveOrder} and installed
 * controlpanel.ldl::UnitSelectionDisplay.MultipleSelection/Orders::BOARD_TRANSPORT
 * allow choosing a different own army before boarding. Server visibility.go::
 * {projectedIndependentUnit,embarkActions} and engine/units.go::embark currently
 * admit only co-located independent/native-singleton passengers. This journey
 * proves MULTIPLE actual distinct passengers fit the received Longship without
 * silently grouping, land-over-water moves, first-unit/transport guesses or an
 * atomic endpoint. Native multi-member/adjacent retail boarding stays a server
 * contract gap, not a client-side army split or a fabricated permission.
 */
/// Original source selection can load two distinct explicit passengers, then the
/// source no-switch-all command unloads them with receipt-only canonical changes.
#[test]
fn accessible_multiple_passengers_board_same_longship_then_native_all_unload() {
    let mut harness = at_port();
    let mut camera = Camera::centered_on_selected(&harness.state);
    for (id, revision) in [("cargo", 7_i64), ("second", 8_i64)] {
        select_passenger(&mut harness, &mut camera, id);
        let before = harness.state.viewer.clone();
        let intent =
            controls::intent_for_label(&harness.state, ControlPanelTab::Unit, "Board Transport")
                .expect("current exact passenger offer");
        assert_eq!(
            intent,
            ControlIntent::SelectedOrder("embark"),
            "original Board control"
        );
        controls::apply_intent(
            intent,
            &mut harness.state,
            &mut harness.ui,
            &mut camera,
            &mut harness.movement,
            Some(&mut harness.authority),
        );
        capture(
            &harness,
            "embark",
            revision,
            json!({"unit_id":id,"transport_id":"carrier"}),
        );
        assert_eq!(
            harness.state.viewer, before,
            "pending never hides passenger or fills slot"
        );
        assert_eq!(
            harness.state.network,
            NetworkStatus::Pending,
            "one explicitly selected passenger at a time"
        );
        no_command(
            &harness,
            "no automatic neighbor/future passenger submission",
        );
        receive_boarding(&mut harness, id, revision);
    }
    assert!(
        harness.state.select_unit(UnitId::from_server_id("carrier")),
        "current only map actor"
    );
    assert!(
        transport::apply(&harness.state, &mut harness.ui, transport::Action::Inspect),
        "source received two-slot body"
    );
    let loaded = harness.state.viewer.as_ref().expect("received");
    assert_eq!(
        loaded
            .units
            .iter()
            .filter(|unit| unit.facts["transport_id"].as_str() == Some("carrier"))
            .count(),
        2_usize,
        "both exact passengers, stock Longship capacity2"
    );
    camera = begin(&mut harness);
    capture(
        &harness,
        "disembark",
        9_i64,
        json!({"unit_id":"cargo","tile_id":"shore"}),
    );
    for (id, revision) in [("cargo", 10_i64), ("second", 11_i64)] {
        let landed = receipt(&harness, id, revision);
        sync::apply(
            &mut harness.authority,
            &mut harness.state,
            &mut harness.ui,
            &mut harness.movement,
            Outcome::Receipt(Box::new(landed)),
        );
        sync::frame(
            Some(&mut harness.authority),
            &mut harness.state,
            &mut harness.ui,
            &mut camera,
            &mut harness.movement,
        );
        if id == "cargo" {
            capture(
                &harness,
                "disembark",
                10_i64,
                json!({"unit_id":"second","tile_id":"shore"}),
            );
        }
    }
    assert_eq!(
        harness.state.units.len(),
        3_usize,
        "all canonical received actors return"
    );
    no_command(&harness, "completed explicit intention is not replayed");
}
/// Supplied closed receipt removes one map actor, retains raw cargo and publishes
/// its current unload offer, while preserving the other passenger's Board choice.
fn receive_boarding(harness: &mut Harness, id: &str, revision: i64) {
    let mut loaded = harness
        .authority
        .session
        .projection
        .clone()
        .expect("source");
    loaded.revision = revision.saturating_add(1_i64);
    let unit = loaded
        .units
        .iter_mut()
        .find(|unit| unit.id == id)
        .expect("exact passenger");
    unit.tile_id.clear();
    unit.facts["transport_id"] = json!("carrier");
    loaded
        .interface
        .legal_actions
        .retain(|action| action.entity_id != id);
    loaded
        .interface
        .legal_actions
        .push(action("disembark", id, "shore"));
    sync::apply(
        &mut harness.authority,
        &mut harness.state,
        &mut harness.ui,
        &mut harness.movement,
        Outcome::Receipt(Box::new(loaded)),
    );
    assert_eq!(
        harness.state.units.len(),
        if id == "cargo" { 2_usize } else { 1_usize },
        "only received membership removes the map actor"
    );
}
/// Current authority does not advertise a full carrier or grouped legacy unit.
/// Missing offers are never a request to split armies or re-use an old body.
#[test]
fn missing_group_or_full_capacity_board_offer_never_becomes_a_local_transfer() {
    for grouped in [true, false] {
        let mut harness = at_port();
        let mut projection = harness.state.viewer.clone().expect("source");
        projection.interface.legal_actions.clear();
        if grouped {
            for unit in projection.units.iter_mut().skip(1_usize) {
                unit.facts["army_id"] = json!("same-multi-member-army");
            }
        } else {
            projection = two_cargo()
                .state
                .viewer
                .expect("full stock Longship fixture");
            let mut incoming = projection.units[1_usize].clone();
            incoming.id = "incoming".to_owned();
            incoming.tile_id = "port".to_owned();
            assert!(
                incoming
                    .facts
                    .as_object_mut()
                    .expect("facts")
                    .remove("transport_id")
                    .is_some(),
                "incoming is not already carried"
            );
            projection.units.push(incoming);
            projection.interface.legal_actions.clear();
        }
        bootstrap_input(&mut harness, projection);
        assert!(
            harness
                .state
                .select_unit(UnitId::from_server_id(if grouped {
                    "cargo"
                } else {
                    "incoming"
                })),
            "explicit own current passenger"
        );
        assert!(
            controls::intent_for_label(&harness.state, ControlPanelTab::Unit, "Board Transport")
                .is_none(),
            "no current offer cannot enable Board"
        );
        let mut camera = Camera::centered_on_selected(&harness.state);
        controls::apply_intent(
            ControlIntent::SelectedOrder("embark"),
            &mut harness.state,
            &mut harness.ui,
            &mut camera,
            &mut harness.movement,
            Some(&mut harness.authority),
        );
        no_command(
            &harness,
            "no speculative army-leave/move/embark or capacity override",
        );
    }
}
/// Match current server's exact closed action shape, without client capabilities.
fn action(route: &str, id: &str, target: &str) -> LegalAction {
    let target_key = if route == "embark" {
        "transport_id"
    } else {
        "tile_id"
    };
    serde_json::from_value(json!({"route":route,"entity_id":id,"target_id":target,"payload":{"unit_id":id,(target_key):target},"fields":["unit_id",target_key]})).expect("closed current transport action")
}
/// Co-located legacy independent units are the ordinary server's admitted case.
fn at_port() -> Harness {
    let mut harness = two_cargo();
    let mut projection = harness.state.viewer.clone().expect("source");
    for unit in projection.units.iter_mut().skip(1_usize) {
        unit.tile_id = "port".to_owned();
        assert!(
            unit.facts
                .as_object_mut()
                .expect("facts")
                .remove("transport_id")
                .is_some(),
            "remove only actual received cargo parent in input fixture"
        );
    }
    projection.interface.legal_actions = vec![
        action("embark", "cargo", "carrier"),
        action("embark", "second", "carrier"),
    ];
    bootstrap_input(&mut harness, projection);
    harness
}
/// Real Next Unit and stable `MULTIPLE_SELECTION` portrait identity, not guessed
/// pixel coordinates or locally grouped units. This is safe during own inspection.
fn select_passenger(harness: &mut Harness, camera: &mut Camera, id: &str) {
    harness.ui.active_tab = ControlPanelTab::Unit;
    let intent = controls::intent_for_label(&harness.state, ControlPanelTab::Unit, "Next Unit")
        .expect("original next-unit control");
    controls::apply_intent(
        intent,
        &mut harness.state,
        &mut harness.ui,
        camera,
        &mut harness.movement,
        Some(&mut harness.authority),
    );
    if !harness.ui.stack_expanded {
        assert!(
            harness.state.selected_unit().is_some(),
            "one press after boarding recovers an eligible own map selection"
        );
        controls::apply_intent(
            ControlIntent::NextUnit,
            &mut harness.state,
            &mut harness.ui,
            camera,
            &mut harness.movement,
            Some(&mut harness.authority),
        );
    }
    let label = stack::entries(&harness.state)
        .into_iter()
        .find(|entry| entry.unit == UnitId::from_server_id(id))
        .expect("received exact source portrait")
        .label;
    assert!(
        stack::activate(&mut harness.state, &mut harness.ui, &label),
        "same stable accessible identity as native portrait callback"
    );
}
/// Initial input goes through the real projection interpreter, not a same-revision
/// stream that correctly cannot replace an already initialized Ready display.
/// All actual subsequent membership changes use own received outcomes above.
fn bootstrap_input(harness: &mut Harness, projection: ServerProjection) {
    harness.state = GameState::from_server_projection(&projection, 1_u8, 1_u64);
    harness.state.popups.clear();
    harness.authority.session.projection = Some(projection);
}

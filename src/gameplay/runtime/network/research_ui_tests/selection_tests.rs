//! Exact movement envelopes and selection through inert receipts/stream races.
use super::{Harness, fixture};
use crate::gameplay::{
    model::{CityId, MapPoint, NetworkStatus, UnitId},
    runtime::{
        apply_finalized_move_path, authority::replace_state_from_projection,
        movement::begin_or_activate_unit_drag, network::Outcome, selection, sync,
    },
    server::ServerProjection,
};
use serde_json::json;
use std::sync::mpsc::TryRecvError;

/// Actual visibility.go stance/membership/retained-intent schema; no transport runs.
fn movement_fixture(exhausted: bool) -> Harness {
    let mut harness = fixture();
    let viewer: ServerProjection = serde_json::from_value(json!({
        "revision":7_i64,"turn":1_u32,"viewer_player_id":"account-7",
        "players":[{"id":"account-7","nation_id":"self","color_index":0_u8},{"id":"account-9","nation_id":"rival","color_index":1_u8}],
        "contract":{"version":2_u32,"features":{"retained_movement_orders":true}},
        "world":{"min_x":0_u16,"min_y":0_u16,"width":24_u16,"height":18_u16},
        "tiles":[{"id":"a","x":5_u16,"y":5_u16,"terrain":"TERRAIN_PLAINS"},{"id":"b","x":6_u16,"y":5_u16,"terrain":"TERRAIN_PLAINS"}],
        "cities":[{"id":"rome","owner_id":"account-7","tile_id":"a","name":"Rome"}],
        "units":[
            {"id":"mover","owner_id":"account-7","tile_id":"a","army_id":"army-a","movement":if exhausted {0_i16} else {100_i16},"max_movement":100_i16},
            {"id":"same-army","owner_id":"account-7","tile_id":"b","army_id":"army-a","movement":100_i16},
            {"id":"sleep","owner_id":"account-7","tile_id":"a","asleep":true,"movement":100_i16},
            {"id":"fort","owner_id":"account-7","tile_id":"a","fortified":true,"movement":100_i16},
            {"id":"cargo","owner_id":"account-7","tile_id":"a","transport_id":"transport","movement":100_i16},
            {"id":"ordered","owner_id":"account-7","tile_id":"a","movement":100_i16},
            {"id":"spent","owner_id":"account-7","tile_id":"a","movement":0_i16},
            {"id":"foreign","owner_id":"account-9","tile_id":"a","movement":100_i16},
            {"id":"unknown-first-move","owner_id":"account-7","tile_id":"a","movement":100_i16},
            {"id":"partly-moved","owner_id":"account-7","tile_id":"a","movement":100_i16,"first_move":false},
            {"id":"needs-orders","owner_id":"account-7","tile_id":"a","movement":100_i16,"first_move":true}
        ],
        "movement_orders":[{"unit_id":"ordered","unit_ids":["ordered"],"tile_id":"a","target_x":10_u16,"target_y":5_u16}],
        "action_intents":[{"command":"set-movement-order","route":"set-movement-order","entity_id":"mover","payload":{"unit_id":"mover"},"fields":["unit_id","target_x","target_y"]}]
    })).expect("accurate owner-private projection");
    harness.state = crate::gameplay::runtime::authority::state_from_authority_projection(
        &harness.authority,
        &viewer,
    );
    harness.authority.session.projection = Some(viewer);
    harness.state.popups.clear();
    assert!(
        harness.state.select_unit(UnitId::from_server_id("mover")),
        "explicit exact mover"
    );
    harness
}

/// Queue through production input/dispatcher with exact immutable envelope assertions.
fn submit(harness: &mut Harness) {
    let id = UnitId::from_server_id("mover");
    assert!(
        begin_or_activate_unit_drag(
            &mut harness.state,
            &mut harness.movement,
            MapPoint::new(5_u16, 5_u16)
        ),
        "source gesture activation"
    );
    apply_finalized_move_path(
        &mut harness.state,
        &mut harness.movement,
        Some(&mut harness.authority),
        id,
        &[MapPoint::new(6_u16, 5_u16)],
    );
    let jobs = harness.jobs.as_ref().expect("inert worker");
    let command = jobs.try_recv().expect("one movement intent");
    assert_eq!(
        command.path, "/game/44/set-movement-order",
        "retained destination, not a simulated move"
    );
    assert_eq!(command.body["unit_id"], "mover", "opaque exact unit");
    assert_eq!(command.body["target_x"], 6_u16, "exact x");
    assert_eq!(command.body["target_y"], 5_u16, "exact y");
    assert_eq!(
        command.body["expected_revision"], 7_i64,
        "captured revision"
    );
    assert_eq!(command.body["session_id"], 71_i64, "captured session");
    assert_eq!(
        jobs.try_recv(),
        Err(TryRecvError::Empty),
        "no automatic second order"
    );
    assert_eq!(
        harness.state.network,
        NetworkStatus::Pending,
        "inert request is pending"
    );
    assert_eq!(
        harness.state.units[0_usize].position,
        MapPoint::new(5_u16, 5_u16),
        "pending intent never moves canonical unit"
    );
    assert_eq!(
        harness.state.selected_unit,
        Some(id),
        "pending intent does not advance selection"
    );
}

/// Full mock snapshot differs only in actual authoritative movement/revision.
fn receipt(harness: &Harness, revision: i64, moved: bool) -> ServerProjection {
    let mut viewer = harness
        .authority
        .session
        .projection
        .clone()
        .expect("viewer");
    viewer.revision = revision;
    if moved {
        "b".clone_into(&mut viewer.units[0_usize].tile_id);
        viewer.units[0_usize].movement = 0_i16;
    }
    viewer
}

/// Every successfully submitted standing order retires manual movement targeting.
#[test]
fn applied_standing_orders_clear_movement_targeting_but_failed_submissions_do_not() {
    for route in ["fortify","sleep","wake","disband"] {
        for connected in [false,true] {
            let mut harness=movement_fixture(false);
            let offer:crate::gameplay::server::interface::LegalAction=serde_json::from_value(json!({"route":route,"entity_id":"mover","payload":{"unit_id":"mover"}})).expect("standing-order offer");
            harness.state.viewer.as_mut().expect("viewer").interface.legal_actions=vec![offer.clone()];
            harness.authority.session.projection=harness.state.viewer.clone();
            assert!(begin_or_activate_unit_drag(&mut harness.state,&mut harness.movement,MapPoint::new(5_u16,5_u16)),"activate before standing order");
            if !connected {drop(harness.jobs.take());}
            let before=harness.state.viewer.clone();
            if matches!(route,"fortify"|"sleep") {
                let mut camera=crate::gameplay::runtime::Camera::centered_on_selected(&harness.state);
                let action=if route=="fortify" {crate::gameplay::ui_model::InGameAction::Fortify}else{crate::gameplay::ui_model::InGameAction::Sentinel};
                crate::gameplay::runtime::apply_ui_action(action,&mut harness.state,&mut harness.ui,&mut camera,&mut harness.movement,Some(&mut harness.authority));
            } else {
                crate::gameplay::runtime::context_input::apply_context_intent(crate::gameplay::ui_model::context::ContextIntent::Submit(offer),&mut harness.state,&mut harness.ui,&mut harness.movement,Some(&mut harness.authority));
            }
            assert_eq!(harness.state.viewer,before,"no speculative standing-order state");
            if connected {
                let job=harness.jobs.as_ref().expect("jobs").try_recv().expect("exact standing order");
                assert_eq!(job.path,format!("/game/44/{route}"),"exact order route");
                assert_eq!(job.body["unit_id"],"mover","same clicked unit");
                assert_eq!(harness.movement.active_unit(),None,"applied {route} ends movement targeting");
                harness.movement.preview_path_to(&harness.state,MapPoint::new(6_u16,5_u16));
                assert!(harness.movement.planned_path().is_empty(),"hover cannot resurrect after {route}");
            } else {
                assert_eq!(harness.movement.active_unit(),Some(UnitId::from_server_id("mover")),"failed {route} never pretends success");
            }
        }
    }
}

#[test]
fn move_selection_mocked_queued_then_executed_receipt_hands_off_once_and_clears_old_activation() {
    let mut harness = movement_fixture(false);
    submit(&mut harness);
    assert_eq!(harness.movement.active_unit(),None,"accepted move retires targeting before any receipt");
    assert!(harness.movement.planned_path().is_empty(),"no retained movement selector");
    let mut queued = receipt(&harness, 8_i64, false);
    "queued".clone_into(&mut queued.interface.planning_status);
    sync::apply(
        &mut harness.authority,
        &mut harness.state,
        &mut harness.ui,
        &mut harness.movement,
        Outcome::Receipt(Box::new(queued)),
    );
    assert_eq!(
        harness.state.selected_unit,
        Some(UnitId::from_server_id("mover")),
        "queued is not executed"
    );
    harness.movement.preview_path_to(&harness.state,MapPoint::new(6_u16,5_u16));
    assert!(harness.movement.planned_path().is_empty(),"queued receipt and hover cannot rearm old unit");
    let mut executed = receipt(&harness, 9_i64, true);
    executed.interface.planning_status.clear();
    sync::apply(
        &mut harness.authority,
        &mut harness.state,
        &mut harness.ui,
        &mut harness.movement,
        Outcome::Snapshot(Box::new(executed.clone())),
    );
    assert_eq!(
        harness.state.selected_unit,
        Some(UnitId::from_server_id("needs-orders")),
        "source first-move preference skips all ineligible units and moved army"
    );
    assert_eq!(
        harness.movement.active_unit(),
        None,
        "no stale green reticle on old mover"
    );
    sync::apply(
        &mut harness.authority,
        &mut harness.state,
        &mut harness.ui,
        &mut harness.movement,
        Outcome::Receipt(Box::new(executed)),
    );
    assert_eq!(
        harness.state.selected_unit,
        Some(UnitId::from_server_id("needs-orders")),
        "receipt following replication does not advance twice"
    );
}

#[test]
fn move_selection_exhausted_extra_order_and_failed_unchanged_recovery_keep_exact_selection() {
    for exhausted in [false, true] {
        let mut harness = movement_fixture(exhausted);
        submit(&mut harness);
        sync::apply(
            &mut harness.authority,
            &mut harness.state,
            &mut harness.ui,
            &mut harness.movement,
            Outcome::Failure("injected lost receipt".to_owned()),
        );
        sync::apply(
            &mut harness.authority,
            &mut harness.state,
            &mut harness.ui,
            &mut harness.movement,
            Outcome::Rejected(crate::gameplay::server::rejection::Rejection::decode(
                422_u16,
                r#"{"code":"movement_blocked","message":"The movement is blocked."}"#,
            )),
        );
        assert_eq!(
            harness.state.selected_unit,
            Some(UnitId::from_server_id("mover")),
            "rejected order cannot advance selection"
        );
        let current = receipt(&harness, 7_i64, false);
        sync::apply(
            &mut harness.authority,
            &mut harness.state,
            &mut harness.ui,
            &mut harness.movement,
            Outcome::Snapshot(Box::new(current)),
        );
        let unchanged = receipt(&harness, 8_i64, false);
        sync::apply(
            &mut harness.authority,
            &mut harness.state,
            &mut harness.ui,
            &mut harness.movement,
            Outcome::Receipt(Box::new(unchanged)),
        );
        assert_eq!(
            harness.state.selected_unit,
            Some(UnitId::from_server_id("mover")),
            "no displacement means no handoff, including exhausted extra order"
        );
        assert_eq!(
            harness.state.units[0_usize].movement_points,
            if exhausted { 0_i16 } else { 100_i16 },
            "receipt alone cannot invent available movement"
        );
    }
}

#[test]
fn city_selection_receipts_preserve_explicit_city_or_none_without_reselecting_startup_unit() {
    let mut harness = movement_fixture(false);
    let id = CityId::from_server_id("rome");
    assert!(
        selection::select_city(
            &mut harness.state,
            &mut harness.ui,
            &mut harness.movement,
            id
        ),
        "exact current city"
    );
    let newer = receipt(&harness, 8_i64, false);
    replace_state_from_projection(&harness.authority, &mut harness.state, &newer);
    assert_eq!(
        harness.state.selected_city,
        Some(id),
        "city reticle survives unrelated receipt"
    );
    assert_eq!(
        harness.state.selected_unit, None,
        "receipt defaults do not restore first unit"
    );
    let mut captured = newer.clone();
    captured.revision = 9_i64;
    "account-9".clone_into(&mut captured.cities[0_usize].owner_id);
    replace_state_from_projection(&harness.authority, &mut harness.state, &captured);
    assert_eq!(
        harness.state.selected_city, None,
        "capture invalidates exact city selection"
    );
    assert_eq!(
        harness.state.selected_unit, None,
        "capture must not silently select unrelated unit"
    );
    replace_state_from_projection(&harness.authority, &mut harness.state, &newer);
    assert_eq!(
        harness.state.selected_city, None,
        "stale receipt cannot resurrect city"
    );
    assert!(
        !selection::select_city(
            &mut harness.state,
            &mut harness.ui,
            &mut harness.movement,
            id
        ),
        "captured city is not locally actionable"
    );
}

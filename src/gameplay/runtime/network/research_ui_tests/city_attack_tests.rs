//! Retail cell targeting, never player-selected defender armies or attack setup.
use super::{Harness, combat_tests::{combat_fixture, respond}, key};
use crate::gameplay::{
    model::{MapPoint, UnitId},
    runtime::{Camera, authority::state_from_authority_projection, context_input, controls, handle_left_click, movement::begin_or_activate_unit_drag, operation_input},
    ui_model::{ControlPanelTab, context::context_at},
};
use sdl2::keyboard::Keycode;
use serde_json::{Value, json};

/// Viewer-shaped legacy independent Warrior or four separate visible city armies.
pub(super) fn fixture(formed: bool) -> Harness {
    let mut harness = combat_fixture("neutral");
    let mut viewer = harness.authority.session.projection.clone().expect("viewer");
    viewer.units[0].facts["attack"] = json!(10_i64);
    viewer.units[0].facts["army_id"] = json!(if formed { "japan" } else { "" });
    viewer.units.truncate(1);
    for index in 1_u8..=4_u8 {
        viewer.units.push(serde_json::from_value(json!({"id":format!("guard-{index}"),"owner_id":"account-9","tile_id":"b","army_id":format!("defender-{index}"),"type_id":"UNIT_WARRIOR"})).expect("public guard"));
    }
    viewer.cities = serde_json::from_value(json!([{"id":"cairo","name":"Cairo","owner_id":"account-9","tile_id":"b","population":1_u8}])).expect("visible foreign city");
    viewer.interface.world = serde_json::from_value(json!({"width":16_i64,"height":12_i64})).ok();
    viewer.interface.action_intents = serde_json::from_value(json!([{"route":"set-movement-order","entity_id":"warrior","payload":{"unit_id":"warrior"},"fields":["unit_id","target_x","target_y"]}])).expect("own movement intent");
    let actions = if formed {
        (1_u8..=4_u8).map(|index| json!({"route":"combat","entity_id":"japan","target_id":format!("defender-{index}"),"payload":{"attacker_army_id":"japan","defender_army_id":format!("defender-{index}")}})).collect::<Vec<Value>>()
    } else {
        vec![json!({"route":"army-create","entity_id":"warrior","payload":{"army_id":"japan","unit_ids":["warrior"]}})]
    };
    viewer.interface.legal_actions = serde_json::from_value(json!(actions)).expect("exact received actions");
    harness.state = state_from_authority_projection(&harness.authority, &viewer);
    harness.authority.session.projection = Some(viewer);
    harness.state.popups.clear();
    assert!(harness.state.select_unit(UnitId::from_server_id("warrior")), "selected Warrior");
    harness
}
/// Four units belonging to one defender army; member quotes repeat identically.
pub(super) fn one_army_fixture() -> Harness {
    let mut harness = fixture(true);
    let viewer = harness.state.viewer.as_mut().expect("viewer");
    for guard in viewer.units.iter_mut().skip(1) { guard.facts["army_id"] = json!("defender-1"); }
    for action in &mut viewer.interface.legal_actions {
        "defender-1".clone_into(&mut action.target_id);
        action.payload["defender_army_id"] = json!("defender-1");
    }
    harness.authority.session.projection = harness.state.viewer.clone();
    harness
}
/// Toolbar and context orders both select a destination, never an enemy member.
pub(super) fn activate(harness: &mut Harness, context: bool) -> Camera {
    let mut camera = Camera::centered_on_selected(&harness.state);
    if context {
        let row = context_at(&harness.state, MapPoint::new(4, 4)).into_iter().find(|row| row.label == "Attack").expect("source context order");
        context_input::apply_context_intent(row.intent, &mut harness.state, &mut harness.ui, &mut harness.movement, Some(&mut harness.authority));
    } else {
        let intent = controls::intent_for_label(&harness.state, ControlPanelTab::Unit, "Attack").expect("source toolbar order");
        let outcome = controls::apply_intent(intent, &mut harness.state, &mut harness.ui, &mut camera, &mut harness.movement, Some(&mut harness.authority));
        assert!(outcome.is_none(), "stays in gameplay");
    }
    assert!(harness.ui.operation.is_none(), "Attack chooses a map cell, never a defender/setup dialog");
    assert!(harness.movement.attack_targeting(), "pending cell target");
    assert!(harness.jobs.as_ref().expect("jobs").try_recv().is_err(), "order activation never dispatches");
    camera
}
/// Actual map destination input; authoritative battle results remain untouched.
pub(super) fn click_city(harness: &mut Harness, camera: &mut Camera) {
    let (x, y) = camera.tile_click_center_to_screen(MapPoint::new(5, 4));
    let outcome = handle_left_click(x, y, &mut harness.state, &mut harness.ui, camera, &mut harness.movement, Some(&mut harness.authority));
    assert!(outcome.is_none(), "city click stays in game");
}
#[test]
fn city_attack_same_army_garrison_uses_one_cell_order_and_original_peace_approval() {
    for context in [false, true] {
        let mut harness = one_army_fixture();
        let before = harness.state.units.clone();
        let mut camera = activate(&mut harness, context);
        click_city(&mut harness, &mut camera);
        assert!(harness.ui.operation.as_ref().is_some_and(|question| !question.confirmation.is_empty()), "cell selection opens only the original peace warning");
        assert!(harness.jobs.as_ref().expect("jobs").try_recv().is_err(), "no war before Yes");
        respond(&mut harness, true);
        let command = harness.jobs.as_ref().expect("jobs").try_recv().expect("one approved cell attack");
        assert_eq!(command.path, "/game/44/combat", "current exact server authorization");
        assert_eq!(command.body["attacker_army_id"], "japan", "selected own army");
        assert_eq!(command.body["defender_army_id"], "defender-1", "only army occupying the observed cell, not a chosen member");
        assert_eq!(command.body["session_id"], 71_i64, "current session");
        assert_eq!(command.body["expected_revision"], 7_i64, "current quote");
        assert_eq!(harness.state.units, before, "no local battle/movement/capture");
        assert!(harness.jobs.as_ref().expect("jobs").try_recv().is_err(), "member quotes coalesce, never four battles");
    }
}
#[test]
fn city_attack_multiple_armies_never_offer_defender_choice_or_submit_partial_battle() {
    for context in [false, true] {
        for one_quote in [false, true] {
            let mut harness = fixture(true);
            if one_quote { harness.state.viewer.as_mut().expect("viewer").interface.legal_actions.truncate(1); }
            let mut camera = activate(&mut harness, context);
            click_city(&mut harness, &mut camera);
            assert!(harness.ui.operation.is_none(), "no arbitrary defender choice or premature peace approval");
            assert!(harness.ui.status_text.contains("whole-cell"), "explain missing server cell battle, not illegal terrain");
            assert!(harness.jobs.as_ref().expect("jobs").try_recv().is_err(), "never choose first/strongest army, fabricate aggregate IDs, move or chain fights");
        }
    }
}
#[test]
fn city_attack_independent_legacy_unit_never_adds_nonretail_formation_prompt() {
    let mut harness = fixture(false);
    assert!(begin_or_activate_unit_drag(&mut harness.state, &mut harness.movement, MapPoint::new(4, 4)), "activate own mover");
    harness.movement.cancel_drag();
    let mut camera = Camera::centered_on_selected(&harness.state);
    click_city(&mut harness, &mut camera);
    assert!(harness.ui.operation.is_none(), "retail assigns armies automatically; no attack setup wizard");
    assert_eq!(harness.ui.status_text,"No current server attack for this cell","missing admission/eligibility is not necessarily a missing army");
    assert!(harness.jobs.as_ref().expect("jobs").try_recv().is_err(), "no implicit or prompted army-create");
}
#[test]
fn city_attack_pending_cell_target_cancels_without_defender_dialog() {
    let mut harness = fixture(true);
    let mut camera = activate(&mut harness, false);
    let outcome = crate::gameplay::runtime::handle_event(&key(Keycode::ESCAPE), &mut harness.state, &mut harness.ui, &mut camera, &mut harness.movement, Some(&mut harness.authority));
    assert!(outcome.is_none() && !harness.movement.attack_targeting(), "Escape clears pending target");
    assert!(harness.ui.operation.is_none(), "no defender modal to cancel");
    assert!(!operation_input::consume(&key(Keycode::RETURN), &mut harness.state, &mut harness.ui, Some(&mut harness.authority)), "no latent default defender choice");
    assert!(harness.jobs.as_ref().expect("jobs").try_recv().is_err(), "no side effects");
}

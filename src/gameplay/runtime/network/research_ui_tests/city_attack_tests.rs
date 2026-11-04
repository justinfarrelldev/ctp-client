//! Guarded-city assault through explicit advertised preparation and defender choices.
use super::{Harness, Outcome, combat_tests::{combat_fixture, respond}, key};
use crate::gameplay::{
    model::{MapPoint, UnitId},
    runtime::{Camera, authority::state_from_authority_projection, controls, cursor::{CursorKind, cursor_for_frame}, handle_left_click, operation_input, sync},
    ui_model::ControlPanelTab,
};
use sdl2::keyboard::Keycode;
use serde_json::{Value, json};

/// Viewer-shaped legacy independent Warrior and four separate visible city armies.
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
    assert!(harness.state.select_unit(UnitId::from_server_id("warrior")), "selected independent Warrior");
    harness
}
/// Selects Attack semantically, leaving target selection free of automatic commands.
pub(super) fn activate(harness: &mut Harness) -> Camera {
    let mut camera = Camera::centered_on_selected(&harness.state);
    let intent = controls::intent_for_label(&harness.state, ControlPanelTab::Unit, "Attack").expect("advertised formation permits Attack preparation");
    let outcome = controls::apply_intent(intent, &mut harness.state, &mut harness.ui, &mut camera, &mut harness.movement, Some(&mut harness.authority));
    assert!(outcome.is_none(), "stays in gameplay");
    camera
}
/// Uses the actual map destination entry and shared cursor, not a dialog shortcut.
fn click_city(harness: &mut Harness, camera: &mut Camera) {
    let target = MapPoint::new(5_u16, 4_u16);
    let (x, y) = camera.tile_click_center_to_screen(target);
    harness.ui.pointer = Some((x, y));
    harness.ui.hovered_tile = Some(target);
    assert_eq!(cursor_for_frame(&harness.state, &harness.ui, &harness.movement), CursorKind::Assault, "a valid preparation/defender choice is not an illegal move");
    let outcome = handle_left_click(x, y, &mut harness.state, &mut harness.ui, camera, &mut harness.movement, Some(&mut harness.authority));
    assert!(outcome.is_none(), "city click stays in game");
}
/// Explicit native choice; merely opening/focusing a chooser does not send anything.
fn enter(harness: &mut Harness) {
    assert!(operation_input::consume(&key(Keycode::RETURN), &mut harness.state, &mut harness.ui, Some(&mut harness.authority)), "chooser consumes Enter");
}
#[test]
fn city_attack_independent_warrior_forms_only_advertised_army_then_chooses_cairo_defender() {
    let mut harness = fixture(false);
    let before = harness.state.units.clone();
    let mut camera = activate(&mut harness);
    assert!(harness.ui.operation.is_none(), "Attack activation cannot submit formation");
    click_city(&mut harness, &mut camera);
    let preparation = harness.ui.operation.as_ref().expect("explicit formation choice");
    assert!(preparation.title.contains("Form army"), "explain prerequisite, not illegal target");
    assert_eq!(preparation.choices.len(), 1_usize, "only received singleton formation");
    assert!(harness.jobs.as_ref().expect("jobs").try_recv().is_err(), "no implicit army creation or war");
    enter(&mut harness);
    let formation_request = harness.jobs.as_ref().expect("jobs").try_recv().expect("explicit formation enqueue");
    assert_eq!(formation_request.path, "/game/44/army-create", "preparation, not a guessed combat");
    assert_eq!(formation_request.body["army_id"], "japan", "server-supplied identity");
    assert_eq!(formation_request.body["unit_ids"], json!(["warrior"]), "exact selected unit only");
    assert_eq!(formation_request.body["session_id"], 71_i64, "exact session");
    assert_eq!(formation_request.body["expected_revision"], 7_i64, "captured formation revision");
    assert_eq!(harness.state.units, before, "no optimistic army or battle");
    let mut receipt = fixture(true).authority.session.projection.expect("formed snapshot");
    receipt.revision = 8_i64;
    sync::apply(&mut harness.authority, &mut harness.state, &mut harness.ui, &mut harness.movement, Outcome::Receipt(Box::new(receipt)));
    assert!(harness.jobs.as_ref().expect("jobs").try_recv().is_err(), "formation receipt never automatically attacks");
    click_city(&mut harness, &mut camera);
    let dialog = harness.ui.operation.as_ref().expect("explicit defender choice");
    assert_eq!(dialog.choices.len(), 4_usize, "four distinct received armies are choices, not ambiguity failure");
    for _step in 0_u8..2_u8 {
        assert!(operation_input::consume(&key(Keycode::DOWN), &mut harness.state, &mut harness.ui, Some(&mut harness.authority)), "native accessible defender navigation");
    }
    assert_eq!(harness.ui.operation.as_ref().expect("chooser").choices[2].label, "Attack defender army 3", "stable readable choice, not an opaque army ID");
    enter(&mut harness);
    assert!(harness.ui.operation.as_ref().is_some_and(|question| !question.confirmation.is_empty()), "defender choice still requires peace approval");
    assert!(harness.jobs.as_ref().expect("jobs").try_recv().is_err(), "no war before Yes");
    respond(&mut harness, true);
    let command = harness.jobs.as_ref().expect("jobs").try_recv().expect("approved defender battle");
    assert_eq!(command.path, "/game/44/combat", "never move into occupied city");
    assert_eq!(command.body["attacker_army_id"], "japan", "received formed army");
    assert_eq!(command.body["defender_army_id"], "defender-3", "explicit third choice, not first fallback or fabricated whole-cell army");
    assert_eq!(command.body["expected_revision"], 8_i64, "fresh battle quote");
    assert_eq!(harness.state.units[0].position, MapPoint::new(4, 4), "server alone resolves movement/combat/capture");
    assert!(harness.jobs.as_ref().expect("jobs").try_recv().is_err(), "one battle only");
}
#[test]
fn city_attack_four_quoted_armies_show_assault_and_cancelable_explicit_choices() {
    let mut harness = fixture(true);
    let mut camera = Camera::centered_on_selected(&harness.state);
    assert!(crate::gameplay::runtime::movement::begin_or_activate_unit_drag(&mut harness.state, &mut harness.movement, MapPoint::new(4, 4)), "activate army");
    harness.movement.cancel_drag();
    click_city(&mut harness, &mut camera);
    assert_eq!(harness.ui.operation.as_ref().expect("chooser").choices.len(), 4_usize, "each advertised defender is independently selectable");
    assert!(operation_input::consume(&key(Keycode::ESCAPE), &mut harness.state, &mut harness.ui, Some(&mut harness.authority)), "cancel explicit chooser");
    assert!(harness.ui.operation.is_none(), "cancel closes chooser");
    assert!(harness.jobs.as_ref().expect("jobs").try_recv().is_err(), "cancel does not form/move/declare war/attack");
}

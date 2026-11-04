//! Guarded-city preparation remains explicit, current, and fully authoritative.
use super::{Harness, city_attack_tests::{activate, fixture}, key};
use crate::gameplay::{
    model::{MapPoint, NetworkStatus, UnitId},
    runtime::{Camera, controls, movement::begin_or_activate_unit_drag, operation_input, selection, sync},
    ui_model::{ControlPanelTab, combat},
};
use sdl2::keyboard::Keycode;
use serde_json::json;

/// Opens the real preparation chooser without confirming its received command.
fn preparation(harness: &mut Harness) {
    let camera = activate(harness);
    let (x, y) = camera.tile_click_center_to_screen(MapPoint::new(5, 4));
    selection::map_click(&mut harness.state, &mut harness.ui, &camera, &mut harness.movement, x, y, Some(&mut harness.authority));
    assert!(harness.ui.operation.is_some(), "explicit preparation modal");
}
#[test]
fn city_attack_formation_requires_exact_capable_singleton_quote() {
    for mode in 0_u8..9_u8 {
        let mut harness = fixture(false);
        let viewer = harness.state.viewer.as_mut().expect("viewer");
        match mode {
            0 => viewer.interface.legal_actions.clear(),
            1 => viewer.interface.legal_actions[0].entity_id = "different-unit".to_owned(),
            2 => viewer.units[0].facts["attack"] = json!(0_i64),
            3 => viewer.units[0].facts["transport_id"] = json!("carrier"),
            4 => viewer.interface.legal_actions[0].payload["unit_ids"] = json!(["warrior", "different-unit"]),
            5 => viewer.interface.legal_actions[0].payload["army_id"] = json!(""),
            6 => {
                let mut conflicting = viewer.interface.legal_actions[0].clone();
                conflicting.payload["army_id"] = json!("different-army");
                viewer.interface.legal_actions.push(conflicting);
            }
            7 => harness.state.network = NetworkStatus::Pending,
            _ => viewer.interface.legal_actions[0].route = "unsupported-army-create".to_owned(),
        }
        assert!(combat::formation(&harness.state, UnitId::from_server_id("warrior")).is_none(), "cannot infer formation in mode {mode}");
        assert!(controls::intent_for_label(&harness.state, ControlPanelTab::Unit, "Attack").is_none(), "not an enabled preparation in mode {mode}");
        assert!(harness.jobs.as_ref().expect("jobs").try_recv().is_err(), "no speculative commands in mode {mode}");
    }
}
#[test]
fn city_attack_preparation_cancel_stale_pending_and_absent_session_never_submit() {
    for mode in 0_u8..4_u8 {
        let mut harness = fixture(false);
        preparation(&mut harness);
        match mode {
            1 => harness.state.viewer.as_mut().expect("viewer").revision = 8_i64,
            2 => harness.state.network = NetworkStatus::Pending,
            _ => {}
        }
        let event = key(if mode == 0_u8 { Keycode::ESCAPE } else { Keycode::RETURN });
        let authority = (mode != 3_u8).then_some(&mut harness.authority);
        assert!(operation_input::consume(&event, &mut harness.state, &mut harness.ui, authority), "modal owns input");
        assert!(harness.jobs.as_ref().expect("jobs").try_recv().is_err(), "no bypass/rebase in mode {mode}");
        assert!(harness.state.viewer.as_ref().expect("viewer").units[0].facts["army_id"].as_str().is_some_and(str::is_empty), "no local army creation");
    }
}
#[test]
fn city_attack_formation_failure_never_assigns_army_or_automatically_attacks() {
    let mut harness = fixture(false);
    preparation(&mut harness);
    assert!(operation_input::consume(&key(Keycode::RETURN), &mut harness.state, &mut harness.ui, Some(&mut harness.authority)), "explicit preparation");
    let _command = harness.jobs.as_ref().expect("jobs").try_recv().expect("formation enqueued");
    sync::apply(&mut harness.authority, &mut harness.state, &mut harness.ui, &mut harness.movement, super::Outcome::Failure("mock formation rejection".to_owned()));
    assert!(harness.state.viewer.as_ref().expect("viewer").units[0].facts["army_id"].as_str().is_some_and(str::is_empty), "failure cannot assign identity");
    assert!(harness.jobs.as_ref().expect("jobs").try_recv().is_err(), "no automatic retry/combat after failure");
}
#[test]
fn city_attack_missing_army_quote_reports_authority_gap_instead_of_invalid_destination() {
    let mut harness = fixture(false);
    harness.state.viewer.as_mut().expect("viewer").interface.legal_actions.clear();
    assert!(begin_or_activate_unit_drag(&mut harness.state, &mut harness.movement, MapPoint::new(4, 4)), "activate independent mover");
    harness.movement.cancel_drag();
    let camera = Camera::centered_on_selected(&harness.state);
    let (x, y) = camera.tile_click_center_to_screen(MapPoint::new(5, 4));
    selection::map_click(&mut harness.state, &mut harness.ui, &camera, &mut harness.movement, x, y, Some(&mut harness.authority));
    assert!(harness.ui.status_text.contains("server"), "explain missing authority rather than calling Cairo illegal");
    assert!(harness.ui.operation.is_none(), "no invented formation choice");
    assert!(harness.jobs.as_ref().expect("jobs").try_recv().is_err(), "no guessed army IDs or move fallback");
}

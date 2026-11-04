//! Retail cell-target safety against partial quotes, stale approval and failures.
use super::{Outcome, city_attack_tests::{activate, click_city, fixture, one_army_fixture}, combat_tests::respond, key};
use crate::gameplay::{
    model::{MapPoint, NetworkStatus, UnitId},
    runtime::{operation_input, sync},
    ui_model::combat,
};
use sdl2::keyboard::Keycode;
use serde_json::json;

#[test]
fn city_attack_distinct_or_unknown_cell_armies_cannot_hide_behind_one_pair_quote() {
    for unknown in [false, true] {
        let mut harness = fixture(true);
        let viewer = harness.state.viewer.as_mut().expect("viewer");
        viewer.interface.legal_actions.truncate(1);
        if unknown { viewer.units[2].facts["army_id"] = serde_json::Value::Null; }
        assert!(combat::target(&harness.state, UnitId::from_server_id("warrior"), MapPoint::new(5, 4)).is_none(), "one advertised pair cannot authorize a partial cell battle");
        assert!(harness.jobs.as_ref().expect("jobs").try_recv().is_err(), "no fabricated authorization");
    }
}
#[test]
fn city_attack_peace_approval_cancel_stale_pending_and_absent_session_never_submit() {
    for mode in 0_u8..4_u8 {
        let mut harness = one_army_fixture();
        let mut camera = activate(&mut harness, false);
        click_city(&mut harness, &mut camera);
        match mode {
            1 => harness.state.viewer.as_mut().expect("viewer").revision = 8_i64,
            2 => harness.state.network = NetworkStatus::Pending,
            _ => {}
        }
        if mode == 0_u8 { respond(&mut harness, false); }
        else {
            for code in [Keycode::TAB, Keycode::TAB, Keycode::RETURN] {
                let authority = (mode != 3_u8).then_some(&mut harness.authority);
                assert!(operation_input::consume(&key(code), &mut harness.state, &mut harness.ui, authority), "original warning owns input");
            }
        }
        assert!(harness.jobs.as_ref().expect("jobs").try_recv().is_err(), "no bypass/rebase in mode {mode}");
    }
}
#[test]
fn city_attack_rejected_cell_attack_never_retries_or_resolves_locally() {
    let mut harness = one_army_fixture();
    let before = harness.state.units.clone();
    let mut camera = activate(&mut harness, false);
    click_city(&mut harness, &mut camera);
    respond(&mut harness, true);
    let _command = harness.jobs.as_ref().expect("jobs").try_recv().expect("approved attack enqueued");
    sync::apply(&mut harness.authority, &mut harness.state, &mut harness.ui, &mut harness.movement, Outcome::Failure("mock cell attack rejection".to_owned()));
    assert_eq!(harness.state.units, before, "failure cannot run battle or move actors");
    assert!(harness.jobs.as_ref().expect("jobs").try_recv().is_err(), "no auto retry/formation/next-defender battle");
}
#[test]
fn city_attack_generic_context_orders_never_leak_defender_choices_when_ids_alias() {
    let mut harness = one_army_fixture();
    let viewer = harness.state.viewer.as_mut().expect("viewer");
    viewer.units[0].facts["army_id"] = json!("warrior");
    for action in &mut viewer.interface.legal_actions {
        "warrior".clone_into(&mut action.entity_id);
        action.payload["attacker_army_id"] = json!("warrior");
    }
    for row in crate::gameplay::ui_model::context::context_at(&harness.state, MapPoint::new(4, 4)) {
        if let crate::gameplay::ui_model::context::ContextIntent::Dialog(dialog) = row.intent {
            assert!(dialog.choices.iter().all(|choice| choice.command.route != "combat"), "generic Orders and Targets cannot restore a defender chooser");
        }
    }
}

#[test]
fn city_attack_same_army_quote_conflicts_are_not_choices_or_order_dependent() {
    for reverse in [false, true] {
        let mut harness = one_army_fixture();
        let viewer = harness.state.viewer.as_mut().expect("viewer");
        viewer.interface.legal_actions[0].payload["defender_army_id"] = json!("different-army");
        if reverse { viewer.interface.legal_actions.reverse(); }
        assert!(combat::actions(&harness.state, UnitId::from_server_id("warrior"), MapPoint::new(5, 4)).is_empty(), "inconsistent quote never becomes a choice");
    }
}

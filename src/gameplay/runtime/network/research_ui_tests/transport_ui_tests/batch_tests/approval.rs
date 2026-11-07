//! One source Yes/No captures the whole explicit multi-cargo intention.
use super::{Harness, Outcome, begin, capture, key, no_command, receipt, sync, two_cargo};
use crate::gameplay::{
    model::{GameState, NetworkStatus},
    runtime::operation_input,
};
use sdl2::keyboard::Keycode;
use serde_json::json;

/// No/ESC destroys this whole captured intention; no first passenger slips out.
#[test]
fn whole_cargo_treaty_no_and_escape_do_not_dispatch_any_passenger() {
    for code in [Keycode::ESCAPE, Keycode::RETURN] {
        let mut harness = foreign();
        let _camera = begin(&mut harness);
        assert_eq!(
            harness
                .ui
                .operation
                .as_ref()
                .and_then(|dialog| dialog.transfer_plan.as_ref())
                .map(crate::gameplay::ui_model::transport::transfers::Plan::len),
            Some(2_usize),
            "whole exact selected/all intent is in this question"
        );
        no_command(&harness, "asking is not dispatch");
        let before = harness.state.viewer.clone();
        if code == Keycode::RETURN {
            harness
                .ui
                .operation
                .as_mut()
                .expect("source question")
                .confirmation_focus =
                Some("MessageBoxDialog.DialogBackground.RightButton".to_owned());
        }
        assert!(
            operation_input::consume(
                &key(code),
                &mut harness.state,
                &mut harness.ui,
                Some(&mut harness.authority)
            ),
            "native source response"
        );
        assert!(
            harness.ui.operation.is_none(),
            "No/ESC closes only the captured question"
        );
        assert_eq!(
            harness.state.viewer, before,
            "no local war, city or cargo mutation"
        );
        no_command(&harness, "No/ESC cannot release a first-cargo fallback");
    }
}
/// One approval permits only this immutable target/identity set. New scope/quote
/// loss before Yes must not deliberately dispatch a known incomplete intention.
#[test]
fn whole_cargo_stale_session_passenger_target_or_missing_offer_cannot_submit_first() {
    for case in 0_u8..5_u8 {
        let mut harness = foreign();
        let _camera = begin(&mut harness);
        harness
            .ui
            .operation
            .as_mut()
            .expect("source question")
            .confirmation_focus = Some("MessageBoxDialog.DialogBackground.LeftButton".to_owned());
        match case {
            0_u8 => harness.state.viewer.as_mut().expect("viewer").revision = 8_i64,
            1_u8 => harness.authority.session.session_id = 72_i64,
            2_u8 => {
                harness.state.viewer.as_mut().expect("viewer").units[2_usize].owner_id =
                    "foreign".to_owned();
            }
            3_u8 => {
                harness
                    .state
                    .viewer
                    .as_mut()
                    .expect("viewer")
                    .tiles
                    .iter_mut()
                    .find(|tile| tile.id == "shore")
                    .expect("target")
                    .x = 3_u16;
            }
            _ => harness
                .state
                .viewer
                .as_mut()
                .expect("viewer")
                .interface
                .legal_actions
                .retain(|action| action.entity_id != "second"),
        }
        assert!(
            operation_input::consume(
                &key(Keycode::SPACE),
                &mut harness.state,
                &mut harness.ui,
                Some(&mut harness.authority)
            ),
            "source explicit Yes"
        );
        no_command(
            &harness,
            &format!("stale whole intent case{case} cannot become a partial first dispatch"),
        );
    }
}
/// Empty foreign-city capture is server-owned; its receipt can authorize the same
/// remaining target without another declaration, hidden defender or repeated dialog.
#[test]
fn whole_cargo_yes_continues_only_after_own_capture_receipt_without_reasking() {
    let mut harness = foreign();
    let mut camera = begin(&mut harness);
    harness
        .ui
        .operation
        .as_mut()
        .expect("source question")
        .confirmation_focus = Some("MessageBoxDialog.DialogBackground.LeftButton".to_owned());
    assert!(
        operation_input::consume(
            &key(Keycode::SPACE),
            &mut harness.state,
            &mut harness.ui,
            Some(&mut harness.authority)
        ),
        "source explicit Yes"
    );
    capture(
        &harness,
        "disembark",
        7_i64,
        json!({"unit_id":"cargo","tile_id":"shore"}),
    );
    assert_eq!(
        harness.state.network,
        NetworkStatus::Pending,
        "only first immutable envelope"
    );
    let mut captured = receipt(&harness, "cargo", 8_i64);
    captured.cities[1_usize].owner_id = "me".to_owned();
    sync::apply(
        &mut harness.authority,
        &mut harness.state,
        &mut harness.ui,
        &mut harness.movement,
        Outcome::Receipt(Box::new(captured)),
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
    assert!(
        harness.ui.operation.is_none(),
        "whole explicit consent, not an unapproved first-cargo default or repeated question"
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
    no_command(&harness, "one whole captured intention completed");
}
/// Actual current public city projection, not assumed foreign ownership or war.
fn foreign() -> Harness {
    let mut harness = two_cargo();
    let mut projection = harness.state.viewer.clone().expect("source");
    projection.cities.push(serde_json::from_value(json!({"id":"foreign","tile_id":"shore","owner_id":"other","name":"Foreign port","population":1_u32})).expect("public foreign city"));
    harness.state = GameState::from_server_projection(&projection, 1_u8, 1_u64);
    harness.state.popups.clear();
    harness.authority.session.projection = Some(projection);
    harness
}

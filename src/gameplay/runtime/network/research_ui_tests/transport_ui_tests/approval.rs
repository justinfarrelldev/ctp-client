//! Unloading cannot silently bypass original hostile-city treaty approval.
use super::{Harness, capture, key, loaded_fixture};
use crate::gameplay::{
    model::{GameState, MapPoint, NetworkStatus},
    runtime::{management_input, operation_input},
    ui_model::{management::ManagerIntent, transport},
};
use sdl2::keyboard::Keycode;
use serde_json::json;
use std::sync::mpsc::TryRecvError;

/// No/ESC and a stale approved descriptor do not consume cargo or declare war.
#[test]
fn cargo_capture_approval_no_escape_and_stale_yes_send_nothing() {
    for case in 0_u8..5_u8 {
        let mut harness = foreign("neutral", "");
        request(&mut harness);
        assert!(
            harness.ui.operation.is_some(),
            "source SLIC treaty question"
        );
        assert_eq!(
            harness.state.network,
            NetworkStatus::Ready,
            "asking is not enqueue"
        );
        let before = harness.state.viewer.clone();
        if case == 0_u8 {
            assert!(
                operation_input::consume(
                    &key(Keycode::ESCAPE),
                    &mut harness.state,
                    &mut harness.ui,
                    Some(&mut harness.authority)
                ),
                "ESC owned by approval"
            );
        } else {
            harness
                .ui
                .operation
                .as_mut()
                .expect("question")
                .confirmation_focus = Some(format!(
                "MessageBoxDialog.DialogBackground.{}",
                if case == 1_u8 {
                    "RightButton"
                } else {
                    "LeftButton"
                }
            ));
            if case == 2_u8 {
                harness.state.viewer.as_mut().expect("viewer").revision = 8_i64;
            }
            if case == 3_u8 {
                harness
                    .state
                    .viewer
                    .as_mut()
                    .expect("viewer")
                    .interface
                    .legal_actions
                    .clear();
            }
            if case == 4_u8 {
                harness.state.viewer.as_mut().expect("viewer").units[1_usize].owner_id =
                    "other".to_owned();
            }
            assert!(
                operation_input::consume(
                    &key(Keycode::RETURN),
                    &mut harness.state,
                    &mut harness.ui,
                    Some(&mut harness.authority)
                ),
                "native exact source response"
            );
        }
        assert_eq!(
            harness.jobs.as_ref().expect("inert jobs").try_recv(),
            Err(TryRecvError::Empty),
            "no declaration/order on No/ESC/stale{case}"
        );
        assert_eq!(
            harness.state.units.len(),
            1_usize,
            "no locally landed attacker{case}"
        );
        if case < 2_u8 {
            assert_eq!(
                harness.state.viewer, before,
                "cancel changes no canonical fact"
            );
        }
    }
}
/// Explicit Yes is an approval for one captured cargo payload, not a second dialog.
#[test]
fn cargo_capture_explicit_yes_or_known_untreatied_hotwar_enqueues_once() {
    for regard in ["neutral", "hotwar"] {
        let mut harness = foreign(regard, "");
        request(&mut harness);
        if regard == "neutral" {
            harness
                .ui
                .operation
                .as_mut()
                .expect("source explicit consent")
                .confirmation_focus =
                Some("MessageBoxDialog.DialogBackground.LeftButton".to_owned());
            assert!(
                operation_input::consume(
                    &key(Keycode::SPACE),
                    &mut harness.state,
                    &mut harness.ui,
                    Some(&mut harness.authority)
                ),
                "native Yes"
            );
        } else {
            assert!(
                harness.ui.operation.is_none(),
                "only known untreatied hotwar skips warning"
            );
        }
        capture(
            &harness,
            "disembark",
            7_i64,
            json!({"unit_id":"cargo","tile_id":"shore"}),
        );
        assert_eq!(
            harness.state.network,
            NetworkStatus::Pending,
            "one approved enqueue"
        );
        assert_eq!(
            harness.jobs.as_ref().expect("jobs").try_recv(),
            Err(TryRecvError::Empty),
            "no separate declare-war or repeat"
        );
        assert_eq!(
            harness.state.viewer.as_ref().expect("viewer").cities[1_usize].owner_id,
            "other",
            "no local capture"
        );
    }
    let mut harness = foreign("hotwar", "union");
    request(&mut harness);
    assert!(
        harness.ui.operation.is_some(),
        "a current treaty always needs approval despite hotwar metadata"
    );
}
/// Captured map destination follows the same exact real submit gateway as toolbar.
fn request(harness: &mut Harness) {
    assert!(
        transport::begin_unload(&harness.state, &mut harness.ui),
        "current selected carrier"
    );
    let command = transport::choose(&harness.state, &mut harness.ui, MapPoint::new(2_u16, 1_u16))
        .expect("exact offered foreign shore");
    management_input::apply(
        ManagerIntent::Submit(command),
        &mut harness.state,
        &mut harness.ui,
        Some(&mut harness.authority),
    );
}
/// Public visible foreign city/relation supplied by server, no knowledge inference.
fn foreign(regard: &str, treaty: &str) -> Harness {
    let mut harness = loaded_fixture();
    let mut projection = harness.state.viewer.clone().expect("viewer");
    projection.cities.push(serde_json::from_value(json!({"id":"foreign-city","tile_id":"shore","owner_id":"other","name":"Foreign port","population":1_u32})).expect("current public city"));
    projection.diplomacy = Some(
        serde_json::from_value(
            json!({"relations":[{"target_player_id":"other","regard":regard,"treaty":treaty}]}),
        )
        .expect("received private treaty relation"),
    );
    harness.state = GameState::from_server_projection(&projection, 1_u8, 1_u64);
    harness.state.popups.clear();
    harness.authority.session.projection = Some(projection);
    harness
}

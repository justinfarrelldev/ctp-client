//! Fileless/native attack journeys with accurate combatActions and inert workers.
use super::{Harness, fixture, key};
use crate::gameplay::{
    model::{MapPoint, NetworkStatus, UnitId},
    runtime::{
        Camera, context_input, controls, handle_left_release,
        movement::begin_or_activate_unit_drag, operation_input,
    },
    ui_model::context::context_at,
};
use sdl2::keyboard::Keycode;
use serde_json::json;
use std::sync::mpsc::TryRecvError;

/// Exact army-level command contract, not a unit-move approximation.
fn combat_fixture(regard: &str) -> Harness {
    let mut harness = fixture();
    let projection=serde_json::from_value(json!({"revision":7_i64,"turn":1_u32,
        "viewer_player_id":"account-7","players":[{"id":"account-7","nation_id":"n1","civilization_id":"JAPANESE","color_index":0_u8},{"id":"account-9","nation_id":"n2","civilization_id":"AMERICANS","color_index":1_u8}],
        "tiles":[{"id":"a","x":4_u16,"y":4_u16,"terrain":"TERRAIN_PLAINS"},{"id":"b","x":5_u16,"y":4_u16,"terrain":"TERRAIN_PLAINS"}],
        "units":[{"id":"warrior","owner_id":"account-7","tile_id":"a","army_id":"japan","type_id":"UNIT_WARRIOR","movement":100_i16},{"id":"archer","owner_id":"account-9","tile_id":"b","army_id":"usa","type_id":"UNIT_ARCHER"}],
        "diplomacy":{"relations":[{"target_player_id":"account-9","regard":regard,"treaty":""}]},
        "legal_actions":[{"route":"combat","entity_id":"japan","target_id":"usa","payload":{"attacker_army_id":"japan","defender_army_id":"usa"}}]
    })).expect("combat projection");
    harness.state = crate::gameplay::runtime::authority::state_from_authority_projection(
        &harness.authority,
        &projection,
    );
    harness.authority.session.projection = Some(projection);
    harness.state.popups.clear();
    assert!(
        harness.state.select_unit(UnitId::from_server_id("warrior")),
        "explicit attacker"
    );
    harness
}
/// Source gesture ends on an enemy even when move planning rejects that cell.
fn drag(harness: &mut Harness) {
    let origin = MapPoint::new(4, 4);
    let target = MapPoint::new(5, 4);
    assert!(
        begin_or_activate_unit_drag(&mut harness.state, &mut harness.movement, origin),
        "start actual gesture"
    );
    let camera = Camera::centered_on_selected(&harness.state);
    let (x, y) = camera.tile_click_center_to_screen(target);
    assert_eq!(
        handle_left_release(
            x,
            y,
            &mut harness.state,
            &mut harness.ui,
            &camera,
            &mut harness.movement,
            Some(&mut harness.authority)
        ),
        None,
        "release stays in gameplay"
    );
}
/// Keyboard source Yes/No consumes input without default approval or map fallthrough.
fn respond(harness: &mut Harness, yes: bool) {
    for code in [
        Keycode::TAB,
        if yes { Keycode::TAB } else { Keycode::RETURN },
        Keycode::RETURN,
    ] {
        if harness.ui.operation.is_some() {
            assert!(
                operation_input::consume(
                    &key(code),
                    &mut harness.state,
                    &mut harness.ui,
                    Some(&mut harness.authority)
                ),
                "modal owns event"
            );
        }
    }
}
/// Inspect exact production-shaped immutable request without a live service.
fn request(harness: &Harness) {
    let command = harness
        .jobs
        .as_ref()
        .expect("jobs")
        .try_recv()
        .expect("one attack");
    assert_eq!(
        command.path, "/game/44/combat",
        "combat route, never move-unit"
    );
    assert_eq!(
        command.body["attacker_army_id"], "japan",
        "exact warrior army"
    );
    assert_eq!(command.body["defender_army_id"], "usa", "exact archer army");
    assert_eq!(
        command.body["expected_revision"], 7_i64,
        "captured revision"
    );
    assert_eq!(command.body["session_id"], 71_i64, "exact session");
    assert_eq!(
        harness.jobs.as_ref().expect("jobs").try_recv(),
        Err(TryRecvError::Empty),
        "only one attack"
    );
    assert_eq!(
        harness.state.units.len(),
        2,
        "queued intent cannot execute battle locally"
    );
}
#[test]
fn combat_drag_source_alert_yes_no_and_war_share_exact_request() {
    for (regard, yes) in [("neutral", false), ("neutral", true), ("hotwar", true)] {
        let mut harness = combat_fixture(regard);
        drag(&mut harness);
        if regard == "neutral" {
            assert_eq!(
                harness.jobs.as_ref().expect("jobs").try_recv(),
                Err(TryRecvError::Empty),
                "no attack before approval"
            );
            let dialog = harness.ui.operation.as_ref().expect("source alert");
            assert_eq!(
                dialog.confirmation[0].id, "ModalWindow",
                "SLIC alert not generic Query"
            );
            assert_eq!(
                dialog.title,
                "This action will break our treaty with the Americans.  Are you sure you wish to continue?",
                "original text with exact public civilization substitution"
            );
            assert_eq!(
                dialog.confirmation[0].rect,
                crate::gameplay::ui_model::MenuRect {
                    x: 366,
                    y: 83,
                    width: 380,
                    height: 184
                },
                "source anchors"
            );
            let no = dialog
                .confirmation
                .iter()
                .find(|widget| widget.node.name == "RightButton")
                .expect("No");
            let yes_button = dialog
                .confirmation
                .iter()
                .find(|widget| widget.node.name == "LeftButton")
                .expect("Yes");
            assert_eq!(
                (&*no.label, &*yes_button.label),
                ("No", "Yes"),
                "source localized buttons"
            );
            assert!(
                yes_button.rect.x < no.rect.x,
                "SLIC responses right to left"
            );
            assert_eq!(
                yes_button.node.field("image10"),
                Some("upbt01aU.tga"),
                "inherited original small button art"
            );
            respond(&mut harness, yes);
        }
        if yes {
            request(&harness);
        } else {
            assert_eq!(
                harness.jobs.as_ref().expect("jobs").try_recv(),
                Err(TryRecvError::Empty),
                "No does nothing"
            );
            assert_eq!(
                harness.state.network,
                NetworkStatus::Ready,
                "no pending fiction"
            );
        }
        assert!(harness.ui.operation.is_none(), "finished question closes");
    }
}
#[test]
fn combat_context_and_order_button_use_same_prewar_guard() {
    for panel in [false, true] {
        let mut harness = combat_fixture("neutral");
        if panel {
            let intent = controls::intent_for_label(
                &harness.state,
                crate::gameplay::ui_model::ControlPanelTab::Unit,
                "Attack",
            )
            .expect("enabled Attack");
            let mut camera = Camera::centered_on_selected(&harness.state);
            let _outcome = controls::apply_intent(
                intent,
                &mut harness.state,
                &mut harness.ui,
                &mut camera,
                &mut harness.movement,
                Some(&mut harness.authority),
            );
        } else {
            let row = context_at(&harness.state, MapPoint::new(4, 4))
                .into_iter()
                .find(|row| row.label == "Attack")
                .expect("context attack");
            context_input::apply_context_intent(
                row.intent,
                &mut harness.state,
                &mut harness.ui,
                &mut harness.movement,
                Some(&mut harness.authority),
            );
            assert!(
                operation_input::consume(
                    &key(Keycode::RETURN),
                    &mut harness.state,
                    &mut harness.ui,
                    Some(&mut harness.authority)
                ),
                "choose exact target"
            );
        }
        assert!(
            harness
                .ui
                .operation
                .as_ref()
                .is_some_and(|dialog| !dialog.confirmation.is_empty()),
            "all origins reach original warning"
        );
        respond(&mut harness, true);
        request(&harness);
    }
}
#[test]
fn combat_pointer_yes_and_unfocused_enter_never_approve_implicitly() {
    use sdl2::{
        event::{Event, WindowEvent},
        mouse::MouseButton,
    };
    let mut harness = combat_fixture("neutral");
    drag(&mut harness);
    assert!(
        operation_input::consume(
            &key(Keycode::RETURN),
            &mut harness.state,
            &mut harness.ui,
            Some(&mut harness.authority)
        ),
        "unfocused Enter consumed"
    );
    assert_eq!(
        harness.jobs.as_ref().expect("jobs").try_recv(),
        Err(TryRecvError::Empty),
        "Enter is not implicit Yes"
    );
    respond_focus_only(&mut harness);
    let event = Event::Window {
        timestamp: 0,
        window_id: 0,
        win_event: WindowEvent::FocusLost,
    };
    assert!(
        operation_input::consume(
            &event,
            &mut harness.state,
            &mut harness.ui,
            Some(&mut harness.authority)
        ),
        "focus loss remains modal"
    );
    assert!(
        harness
            .ui
            .operation
            .as_ref()
            .expect("dialog")
            .confirmation_focus
            .is_none(),
        "focus loss discards armed affirmative"
    );
    let yes = harness
        .ui
        .operation
        .as_ref()
        .expect("dialog")
        .confirmation
        .iter()
        .find(|widget| widget.node.name == "LeftButton")
        .expect("Yes descriptor")
        .rect;
    let pointer_event = Event::MouseButtonDown {
        timestamp: 0,
        window_id: 0,
        which: 0,
        mouse_btn: MouseButton::Left,
        clicks: 1,
        x: yes.x.saturating_add(1_i32),
        y: yes.y.saturating_add(1_i32),
    };
    assert!(
        operation_input::consume(
            &pointer_event,
            &mut harness.state,
            &mut harness.ui,
            Some(&mut harness.authority)
        ),
        "pointer uses exact source Yes descriptor"
    );
    request(&harness);
}
/// Arms but never activates the explicit affirmative for a focus-loss regression.
fn respond_focus_only(harness: &mut Harness) {
    for _index in 0_u8..2_u8 {
        assert!(
            operation_input::consume(
                &key(Keycode::TAB),
                &mut harness.state,
                &mut harness.ui,
                Some(&mut harness.authority)
            ),
            "explicit button focus"
        );
    }
}
#[test]
fn combat_stale_pending_and_missing_session_cannot_approve_or_rebase() {
    for mode in 0_u8..4_u8 {
        let mut harness = combat_fixture("neutral");
        drag(&mut harness);
        match mode {
            0 => harness.state.viewer.as_mut().expect("viewer").revision = 8_i64,
            1 => harness.state.network = NetworkStatus::Pending,
            2 => {}
            _ => {
                harness
                    .authority
                    .session
                    .projection
                    .as_mut()
                    .expect("projection")
                    .revision = 8_i64;
            }
        }
        if mode == 2 {
            for code in [Keycode::TAB, Keycode::TAB, Keycode::RETURN] {
                assert!(
                    operation_input::consume(&key(code), &mut harness.state, &mut harness.ui, None),
                    "missing session remains modal"
                );
            }
        } else {
            respond(&mut harness, true);
        }
        assert!(
            harness.ui.operation.is_some(),
            "failed approval stays captured"
        );
        assert_eq!(
            harness.jobs.as_ref().expect("jobs").try_recv(),
            Err(TryRecvError::Empty),
            "no stale/pending/no-session enqueue"
        );
        assert!(
            operation_input::consume(
                &key(Keycode::ESCAPE),
                &mut harness.state,
                &mut harness.ui,
                Some(&mut harness.authority)
            ),
            "cancel always available"
        );
        assert!(harness.ui.operation.is_none(), "ESC closes only query");
    }
}

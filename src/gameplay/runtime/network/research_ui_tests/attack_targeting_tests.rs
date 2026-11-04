//! Fileless/native target-selection versus combat-execution authority regressions.
use super::{
    Harness,
    combat_tests::{combat_fixture, respond},
    key,
};
use crate::gameplay::{
    model::{MapPoint, NetworkStatus, UnitId},
    runtime::{
        Camera, authority::state_from_authority_projection, controls, handle_event,
        handle_left_click, handle_left_release,
    },
    ui_model::ControlPanelTab,
};
use sdl2::{
    event::{Event, WindowEvent},
    keyboard::Keycode,
    mouse::MouseButton,
};
use serde_json::{Value, json};

/// Current capable army and movement intent, but no advertised adjacent combat pair.
fn fixture() -> Harness {
    let mut harness = combat_fixture("neutral");
    let mut viewer = harness
        .authority
        .session
        .projection
        .clone()
        .expect("viewer");
    viewer.interface.legal_actions.clear();
    viewer.units[0_usize].facts["attack"] = json!(10_i64);
    viewer.units[0_usize].facts["domain"] = json!("land");
    viewer.interface.action_intents=serde_json::from_value(json!([{"route":"set-movement-order","entity_id":"warrior","payload":{"unit_id":"warrior"},"fields":["unit_id","target_x","target_y"]}])).expect("movement intent contract");
    harness.state = state_from_authority_projection(&harness.authority, &viewer);
    harness.authority.session.projection = Some(viewer);
    harness.state.popups.clear();
    assert!(
        harness.state.select_unit(UnitId::from_server_id("warrior")),
        "selected capable army"
    );
    harness
}
/// Accessible Attack activation plus its actual native trailing button release.
fn activate(harness: &mut Harness, camera: &mut Camera) {
    let intent = controls::intent_for_label(&harness.state, ControlPanelTab::Unit, "Attack")
        .expect("capable Warrior can choose an attack target");
    let outcome = controls::apply_intent(
        intent,
        &mut harness.state,
        &mut harness.ui,
        camera,
        &mut harness.movement,
        Some(&mut harness.authority),
    );
    assert!(
        outcome.is_none() && harness.ui.operation.is_none(),
        "no quote cannot execute combat or declare war"
    );
    assert_eq!(
        harness.movement.active_unit(),
        Some(UnitId::from_server_id("warrior")),
        "exact selected attacker"
    );
    let button = controls::order_rect(1_i32);
    let released = handle_left_release(
        button.x.saturating_add(5_i32),
        button.y.saturating_add(5_i32),
        &mut harness.state,
        &mut harness.ui,
        camera,
        &mut harness.movement,
        Some(&mut harness.authority),
    );
    assert!(
        released.is_none() && harness.movement.attack_targeting(),
        "trailing UI release retains pending target selection"
    );
}
/// Rejects empty-cell fallthrough and fake movement-path feedback in Attack mode.
fn reject_empty(harness: &mut Harness, camera: &mut Camera) {
    let point = MapPoint::new(6_u16, 4_u16);
    harness.movement.preview_path_to(&harness.state, point);
    assert!(
        harness.movement.planned_path().is_empty(),
        "Attack is not a movement preview"
    );
    let (x, y) = camera.tile_click_center_to_screen(point);
    harness.ui.pointer = Some((x, y));
    harness.ui.hovered_tile = Some(point);
    assert_eq!(
        crate::gameplay::runtime::cursor::cursor_for_frame(
            &harness.state,
            &harness.ui,
            &harness.movement
        ),
        crate::gameplay::runtime::cursor::CursorKind::NoMove,
        "invalid attack target is not a movement cursor"
    );
    let down = handle_left_click(
        x,
        y,
        &mut harness.state,
        &mut harness.ui,
        camera,
        &mut harness.movement,
        Some(&mut harness.authority),
    );
    let up = handle_left_release(
        x,
        y,
        &mut harness.state,
        &mut harness.ui,
        camera,
        &mut harness.movement,
        Some(&mut harness.authority),
    );
    assert!(down.is_none() && up.is_none(), "empty target stays in game");
    assert!(
        harness.jobs.as_ref().expect("jobs").try_recv().is_err(),
        "no empty-cell movement or invented combat"
    );
}
/// A later real-shaped quote uses its fresh revision and existing explicit war approval.
fn confirm_received_target(harness: &mut Harness, camera: &mut Camera) {
    let mut quote = harness
        .authority
        .session
        .projection
        .clone()
        .expect("viewer");
    quote.revision = 8_i64;
    quote.interface.legal_actions=serde_json::from_value(json!([{"route":"combat","entity_id":"japan","target_id":"usa","payload":{"attacker_army_id":"japan","defender_army_id":"usa"}}])).expect("received army quote");
    harness.state = state_from_authority_projection(&harness.authority, &quote);
    harness.authority.session.projection = Some(quote);
    harness.state.popups.clear();
    assert!(
        harness.state.select_unit(UnitId::from_server_id("warrior")),
        "same actor after refresh"
    );
    let (x, y) = camera.tile_click_center_to_screen(MapPoint::new(5_u16, 4_u16));
    let clicked = handle_left_click(
        x,
        y,
        &mut harness.state,
        &mut harness.ui,
        camera,
        &mut harness.movement,
        Some(&mut harness.authority),
    );
    assert!(
        clicked.is_none() && harness.ui.operation.is_some(),
        "quoted foreign target at peace asks Yes/No"
    );
    respond(harness, true);
    let command = harness
        .jobs
        .as_ref()
        .expect("jobs")
        .try_recv()
        .expect("confirmed attack");
    assert_eq!(command.path, "/game/44/combat", "not a movement order");
    assert_eq!(command.body["attacker_army_id"], "japan", "selected army");
    assert_eq!(command.body["defender_army_id"], "usa", "advertised target");
    assert_eq!(
        command.body["expected_revision"], 8_i64,
        "fresh quote, not picker revision"
    );
    assert_eq!(command.body["session_id"], 71_i64, "exact session");
    assert!(
        harness.jobs.as_ref().expect("jobs").try_recv().is_err(),
        "one immutable command"
    );
}

#[test]
fn combat_attack_button_enters_target_selection_without_a_preexisting_combat_quote() {
    let mut harness = fixture();
    let before = harness.state.units.clone();
    let mut camera = Camera::centered_on_selected(&harness.state);
    activate(&mut harness, &mut camera);
    reject_empty(&mut harness, &mut camera);
    assert_eq!(
        harness.state.units, before,
        "targeting cannot move or fight locally"
    );
    confirm_received_target(&mut harness, &mut camera);
    assert_eq!(
        harness.state.units, before,
        "enqueue cannot resolve a battle locally"
    );
}
#[test]
fn combat_attack_picker_cancels_on_escape_right_click_and_focus_loss() {
    for event in [
        key(Keycode::ESCAPE),
        Event::MouseButtonDown {
            timestamp: 0_u32,
            window_id: 0_u32,
            which: 0_u32,
            mouse_btn: MouseButton::Right,
            clicks: 1_u8,
            x: 400_i32,
            y: 280_i32,
        },
        Event::Window {
            timestamp: 0_u32,
            window_id: 0_u32,
            win_event: WindowEvent::FocusLost,
        },
    ] {
        let mut harness = fixture();
        let mut camera = Camera::centered_on_selected(&harness.state);
        activate(&mut harness, &mut camera);
        let outcome = handle_event(
            &event,
            &mut harness.state,
            &mut harness.ui,
            &mut camera,
            &mut harness.movement,
            Some(&mut harness.authority),
        );
        assert!(
            outcome.is_none() && !harness.movement.attack_targeting(),
            "cancellation clears pending attack without approval"
        );
        assert!(
            harness.jobs.as_ref().expect("jobs").try_recv().is_err(),
            "no command on cancel"
        );
    }
}
#[test]
fn combat_attack_picker_retires_the_old_actor_after_selection_changes() {
    let mut harness = fixture();
    let mut viewer = harness
        .authority
        .session
        .projection
        .clone()
        .expect("viewer");
    let mut second = viewer.units[0_usize].clone();
    second.id = "second".to_owned();
    second.facts["army_id"] = json!("second-army");
    viewer.units.push(second);
    harness.state = state_from_authority_projection(&harness.authority, &viewer);
    harness.authority.session.projection = Some(viewer);
    harness.state.popups.clear();
    assert!(
        harness.state.select_unit(UnitId::from_server_id("warrior")),
        "first actor"
    );
    let mut camera = Camera::centered_on_selected(&harness.state);
    activate(&mut harness, &mut camera);
    assert!(
        harness.state.select_unit(UnitId::from_server_id("second")),
        "different explicit actor"
    );
    harness
        .movement
        .preview_path_to(&harness.state, MapPoint::new(6_u16, 4_u16));
    assert!(
        !harness.movement.attack_targeting() && harness.movement.active_unit().is_none(),
        "hover cannot keep targeting with the previously selected army"
    );
    assert!(
        harness.jobs.as_ref().expect("jobs").try_recv().is_err(),
        "selection changes never enqueue a battle"
    );
}

#[test]
fn combat_attack_picker_does_not_invent_capability_or_authority() {
    for case in [
        "missing-attack",
        "zero-attack",
        "missing-army",
        "cargo",
        "missing-intent",
        "wrong-intent-unit",
        "pending",
        "resync",
    ] {
        let mut harness = fixture();
        let mut viewer = harness
            .authority
            .session
            .projection
            .clone()
            .expect("viewer");
        match case {
            "missing-attack" => viewer.units[0_usize].facts["attack"] = Value::Null,
            "zero-attack" => viewer.units[0_usize].facts["attack"] = json!(0_i64),
            "missing-army" => viewer.units[0_usize].facts["army_id"] = Value::Null,
            "cargo" => viewer.units[0_usize].facts["transport_id"] = json!("ship"),
            "missing-intent" => viewer.interface.action_intents.clear(),
            "wrong-intent-unit" => {
                viewer.interface.action_intents[0_usize].entity_id = "other".to_owned();
            }
            _ => {}
        }
        harness.state = state_from_authority_projection(&harness.authority, &viewer);
        harness.state.popups.clear();
        assert!(
            harness.state.select_unit(UnitId::from_server_id("warrior")),
            "explicit unit"
        );
        if case == "pending" {
            harness.state.network = NetworkStatus::Pending;
        }
        if case == "resync" {
            harness.state.network = NetworkStatus::Resynchronizing;
        }
        assert!(
            controls::intent_for_label(&harness.state, ControlPanelTab::Unit, "Attack").is_none(),
            "{case}: no guessed capability or authority"
        );
    }
}

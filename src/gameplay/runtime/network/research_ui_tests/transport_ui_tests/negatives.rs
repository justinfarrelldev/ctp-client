//! Real native/local transfer ownership and stale/negative contract regressions.
use super::{Harness, capture, key, loaded_fixture};
use crate::gameplay::{
    model::{GameState, MapPoint, NetworkStatus},
    runtime::{
        Camera,
        cursor::{self, CursorKind},
        events, management_input,
    },
    server::ServerProjection,
    ui_model::{
        management::ManagerIntent,
        transport::{self, Action},
    },
};
use sdl2::{
    event::{Event, WindowEvent},
    keyboard::{Keycode, Mod},
    mouse::MouseButton,
};
use serde_json::json;
use std::sync::mpsc::TryRecvError;

/// Same revision alone is not proof that a ship/passenger is still the capture.
#[test]
fn changed_same_revision_carrier_or_passenger_retires_the_unload_capture() {
    for case in 0_u8..7_u8 {
        let mut harness = loaded_fixture();
        assert!(
            transport::begin_unload(&harness.state, &mut harness.ui),
            "initial target"
        );
        let mut changed = harness.state.viewer.clone().expect("viewer");
        match case {
            0_u8 => changed.units[0_usize].tile_id = "shore".to_owned(),
            1_u8 => changed.units[0_usize].facts["movement"] = json!(0_i16),
            2_u8 => changed.units[0_usize].facts["cargo_capacity"] = json!(4_u8),
            3_u8 => changed.units[1_usize].type_id = "UNIT_HOPLITE".to_owned(),
            4_u8 => changed.units[1_usize].facts["movement"] = json!(0_i16),
            5_u8 => changed.units[1_usize].facts["health"] = json!(1_u8),
            _ => changed.units[1_usize].facts["transport_id"] = json!("other-carrier"),
        }
        replace(&mut harness, changed);
        assert!(
            transport::choose(&harness.state, &mut harness.ui, MapPoint::new(2_u16, 1_u16))
                .is_none(),
            "changed source context{case} cannot reuse a revision-only capture"
        );
        assert!(
            !harness.ui.management.transport.targeting(),
            "stale mode{case} is retired"
        );
        no_commands(&harness);
    }
}
/// Current UI data can expose no own scope rather than invent partial cargo counts.
#[test]
fn foreign_duplicate_stale_malformed_or_map_positioned_cargo_never_binds_a_switch() {
    for case in 0_u8..7_u8 {
        let mut harness = loaded_fixture();
        let mut projection = harness.state.viewer.clone().expect("viewer");
        match case {
            0_u8 => projection.units[1_usize].owner_id = "foreign".to_owned(),
            1_u8 => projection.units.push(projection.units[1_usize].clone()),
            2_u8 => projection.units[1_usize].facts["stale"] = json!(true),
            3_u8 => projection.units[1_usize].facts["transport_id"] = serde_json::Value::Null,
            4_u8 => projection.units[1_usize].tile_id = "port".to_owned(),
            5_u8 => projection.units[1_usize].facts["in_space"] = json!(true),
            _ => projection.units[0_usize].facts["cargo_capacity"] = json!("2"),
        }
        replace(&mut harness, projection);
        assert!(
            !transport::can_unload(&harness.state),
            "no partial/foreign capability{case}"
        );
        assert!(
            !transport::apply(&harness.state, &mut harness.ui, Action::Inspect),
            "no false manifest{case}"
        );
        assert!(
            transport::widgets(&harness.state, &harness.ui).is_empty(),
            "unknown is not a black known-empty meter{case}"
        );
        no_commands(&harness);
    }
}
/// More than one passenger requires explicit identity, never first in raw array.
#[test]
fn multiple_cargo_all_default_and_explicit_nonfirst_selection_never_mutate_membership() {
    let mut harness = loaded_fixture();
    let mut projection = harness.state.viewer.clone().expect("viewer");
    let mut second = projection.units[1_usize].clone();
    second.id = "cargo-second".to_owned();
    projection.units.push(second);
    let mut offer = projection.interface.legal_actions[0_usize].clone();
    offer.entity_id = "cargo-second".to_owned();
    offer.payload["unit_id"] = json!("cargo-second");
    projection.interface.legal_actions.push(offer);
    replace(&mut harness, projection);
    assert!(
        transport::begin_unload(&harness.state, &mut harness.ui),
        "opens source panel"
    );
    assert!(
        transport::visible(&harness.state, &harness.ui)
            && harness.ui.management.transport.targeting(),
        "source no-switch all-cargo target mode, no first-cargo dispatch or popup"
    );
    no_commands(&harness);
    assert!(
        transport::apply(
            &harness.state,
            &mut harness.ui,
            Action::Toggle("cargo-second".to_owned())
        ),
        "explicit second slot"
    );
    assert!(
        transport::begin_unload(&harness.state, &mut harness.ui),
        "target exact second"
    );
    let command = transport::choose(&harness.state, &mut harness.ui, MapPoint::new(2_u16, 1_u16))
        .expect("offered shore");
    assert_eq!(
        command.payload,
        json!({"unit_id":"cargo-second","tile_id":"shore"}),
        "not the first cargo or carrier"
    );
    management_input::apply(
        ManagerIntent::Submit(command),
        &mut harness.state,
        &mut harness.ui,
        Some(&mut harness.authority),
    );
    capture(
        &harness,
        "disembark",
        7_i64,
        json!({"unit_id":"cargo-second","tile_id":"shore"}),
    );
    no_commands(&harness);
    assert_eq!(
        harness.state.viewer.as_ref().expect("viewer").units.len(),
        3_usize,
        "no speculative removal"
    );
    assert!(
        !transport::begin_unload(&harness.state, &mut harness.ui),
        "Pending cannot enqueue a second transfer"
    );
}
/// Every cancellation happens before another native consumer can submit movement.
#[test]
fn unload_escape_right_focus_hide_minimize_leave_and_quote_loss_cancel_without_orders() {
    for event in [
        key(Keycode::ESCAPE),
        Event::MouseButtonDown {
            timestamp: 0_u32,
            window_id: 0_u32,
            which: 0_u32,
            mouse_btn: MouseButton::Right,
            clicks: 1_u8,
            x: 400_i32,
            y: 300_i32,
        },
        window(WindowEvent::FocusLost),
        window(WindowEvent::Hidden),
        window(WindowEvent::Minimized),
        window(WindowEvent::Leave),
    ] {
        let mut harness = loaded_fixture();
        assert!(
            transport::begin_unload(&harness.state, &mut harness.ui),
            "capture"
        );
        let mut camera = Camera::centered_on_selected(&harness.state);
        events::dispatch_event(
            &event,
            &mut harness.state,
            &mut harness.ui,
            &mut camera,
            &mut harness.movement,
            Some(&mut harness.authority),
        );
        assert!(
            !harness.ui.management.transport.targeting(),
            "explicit cancellation{event:?}"
        );
        assert!(
            harness.ui.operation.is_none() && harness.ui.context.is_none(),
            "cancel cannot open another order/context"
        );
        no_commands(&harness);
    }
    for pending in [false, true] {
        let mut harness = loaded_fixture();
        assert!(
            transport::begin_unload(&harness.state, &mut harness.ui),
            "capture"
        );
        if pending {
            harness.state.network = NetworkStatus::Pending;
        } else {
            harness
                .state
                .viewer
                .as_mut()
                .expect("viewer")
                .interface
                .legal_actions
                .clear();
        }
        assert!(
            transport::choose(&harness.state, &mut harness.ui, MapPoint::new(2_u16, 1_u16))
                .is_none(),
            "Pending/same-rev quote loss"
        );
        no_commands(&harness);
    }
}
/// Original valid/invalid cursors and native map cell resolve exactly one quote.
#[test]
fn native_unload_map_cell_and_release_send_one_exact_cargo_not_ship_movement() {
    let mut harness = loaded_fixture();
    let mut camera = Camera::centered_on_selected(&harness.state);
    events::dispatch_event(
        &key(Keycode::U),
        &mut harness.state,
        &mut harness.ui,
        &mut camera,
        &mut harness.movement,
        Some(&mut harness.authority),
    );
    let arrow = native_key(Keycode::UP, Mod::NUMMOD, false);
    events::dispatch_event(
        &arrow,
        &mut harness.state,
        &mut harness.ui,
        &mut camera,
        &mut harness.movement,
        Some(&mut harness.authority),
    );
    assert!(
        harness.ui.management.transport.targeting(),
        "camera arrows with lock modifiers retain explicit target ownership"
    );
    let repeat = native_key(Keycode::U, Mod::NOMOD, true);
    events::dispatch_event(
        &repeat,
        &mut harness.state,
        &mut harness.ui,
        &mut camera,
        &mut harness.movement,
        Some(&mut harness.authority),
    );
    assert!(
        harness.ui.management.transport.targeting(),
        "OS repeat must not toggle/restart target mode"
    );
    let point = MapPoint::new(2_u16, 1_u16);
    let (x, y) = camera.tile_click_center_to_screen(point);
    harness.ui.pointer = Some((x, y));
    harness.ui.hovered_tile = Some(point);
    assert_eq!(
        cursor::cursor_for_frame(&harness.state, &harness.ui, &harness.movement),
        CursorKind::Unload,
        "source legal cargo cursor without a fabricated active cargo actor"
    );
    assert_eq!(
        CursorKind::Unload.art(),
        (66_u16, (13_i32, 13_i32)),
        "LDL cursor68 maps UC066, not numeric index filename"
    );
    harness.ui.hovered_tile = Some(MapPoint::new(1_u16, 1_u16));
    assert_eq!(
        cursor::cursor_for_frame(&harness.state, &harness.ui, &harness.movement),
        CursorKind::NoUnload,
        "invalid current quote"
    );
    harness.ui.hovered_tile = Some(point);
    for down in [true, false] {
        let event = if down {
            Event::MouseButtonDown {
                timestamp: 0_u32,
                window_id: 0_u32,
                which: 0_u32,
                mouse_btn: MouseButton::Left,
                clicks: 1_u8,
                x,
                y,
            }
        } else {
            Event::MouseButtonUp {
                timestamp: 0_u32,
                window_id: 0_u32,
                which: 0_u32,
                mouse_btn: MouseButton::Left,
                clicks: 1_u8,
                x,
                y,
            }
        };
        events::dispatch_event(
            &event,
            &mut harness.state,
            &mut harness.ui,
            &mut camera,
            &mut harness.movement,
            Some(&mut harness.authority),
        );
    }
    capture(
        &harness,
        "disembark",
        7_i64,
        json!({"unit_id":"cargo","tile_id":"shore"}),
    );
    no_commands(&harness);
    assert!(
        harness.ui.operation.is_none() && !harness.ui.management.transport.targeting(),
        "no target wizard/release replay"
    );
}
/// Exact parent-link transitions use only unique own carriers; a repeated or
/// contradictory private projection cannot fabricate loading sound/history.
#[test]
fn received_transport_audio_rejects_foreign_duplicate_unknown_or_cross_carrier_history() {
    use crate::gameplay::audio::{SoundRequest, UnitSound};
    for case in 0_u8..8_u8 {
        let harness = loaded_fixture();
        let mut loaded = harness.state.viewer.clone().expect("loaded viewer");
        let mut before = loaded.clone();
        before.revision = 6_i64;
        before.units[1_usize].tile_id = "port".to_owned();
        before.units[1_usize]
            .facts
            .as_object_mut()
            .expect("facts")
            .remove("transport_id");
        match case {
            0_u8 => loaded.units[1_usize].owner_id = "foreign".to_owned(),
            1_u8 => loaded.units.push(loaded.units[1_usize].clone()),
            2_u8 => loaded.units[0_usize].owner_id = "foreign".to_owned(),
            3_u8 => loaded.units[1_usize].facts["transport_id"] = serde_json::Value::Null,
            4_u8 => before.units[0_usize].facts["stale"] = json!(true),
            5_u8 => loaded.units[0_usize].type_id = "UNIT_DESTROYER".to_owned(),
            6_u8 => {
                before.units[1_usize].tile_id.clear();
                before.units[1_usize].facts["transport_id"] = json!("other-carrier");
            }
            _ => before = loaded.clone(),
        }
        let old = GameState::from_server_projection(&before, 1_u8, 1_u64);
        let new = GameState::from_server_projection(&loaded, 1_u8, 1_u64);
        let mut ui = crate::gameplay::ui_model::InGameUiModel::default();
        crate::gameplay::runtime::sound_input::received(&old, &new, &mut ui);
        assert!(
            !ui.sound_requests.iter().any(|request| matches!(
                *request,
                SoundRequest::Unit(_, UnitSound::Load | UnitSound::Unload | UnitSound::Move)
            )),
            "no inferred/foreign/duplicate carrier transition or passenger footsteps{case}"
        );
    }
}
/// Native source picture/switch activation and Tab/Shift-Tab own only cargo;
/// selecting local switches remains safe while a separate order is Pending.
#[test]
fn source_cargo_mouse_tab_space_and_pending_local_selection_share_exact_widget_identity() {
    let mut harness = loaded_fixture();
    let mut projection = harness.state.viewer.clone().expect("viewer");
    let mut second = projection.units[1_usize].clone();
    second.id = "second".to_owned();
    projection.units.push(second);
    replace(&mut harness, projection);
    let mut camera = Camera::centered_on_selected(&harness.state);
    let before = harness.state.viewer.clone();
    click_widget(
        &mut harness,
        &mut camera,
        "UnitSelectionDisplay.SingleSelect.Icon",
    );
    assert!(
        transport::visible(&harness.state, &harness.ui),
        "native portrait callback"
    );
    for (event, expected) in [
        (key(Keycode::TAB), "Cargo0"),
        (key(Keycode::TAB), "Cargo1"),
        (native_key(Keycode::TAB, Mod::LSHIFTMOD, false), "Cargo0"),
        (native_key(Keycode::TAB, Mod::LSHIFTMOD, false), "Cargo1"),
    ] {
        events::dispatch_event(
            &event,
            &mut harness.state,
            &mut harness.ui,
            &mut camera,
            &mut harness.movement,
            Some(&mut harness.authority),
        );
        assert_eq!(
            harness.ui.management.focused.as_deref(),
            Some(format!("UnitSelectionDisplay.TransportSelect.{expected}").as_str()),
            "exact bounded source slot focus"
        );
    }
    harness.state.network = NetworkStatus::Pending;
    events::dispatch_event(
        &key(Keycode::SPACE),
        &mut harness.state,
        &mut harness.ui,
        &mut camera,
        &mut harness.movement,
        Some(&mut harness.authority),
    );
    assert!(
        transport::widgets(&harness.state, &harness.ui)
            .iter()
            .any(
                |widget| widget.id == "UnitSelectionDisplay.TransportSelect.Cargo1"
                    && widget.selected
            ),
        "Pending permits the exact local non-first toggle"
    );
    click_widget(
        &mut harness,
        &mut camera,
        "UnitSelectionDisplay.TransportSelect.Cargo0",
    );
    assert_eq!(
        transport::widgets(&harness.state, &harness.ui)
            .iter()
            .filter(|widget| widget.selected)
            .count(),
        2_usize,
        "independent source switches, no exclusive invented roster"
    );
    assert_eq!(
        harness.state.viewer, before,
        "no canonical edit or synthesized map actor"
    );
    no_commands(&harness);
}
/// Resolve native hit coordinates from the actual accessible source identity.
fn click_widget(harness: &mut Harness, camera: &mut Camera, id: &str) {
    let widget = transport::widgets(&harness.state, &harness.ui)
        .into_iter()
        .find(|widget| widget.id == id && widget.intent.is_some())
        .expect("current accessible source control");
    let x = widget
        .rect
        .x
        .saturating_add(i32::try_from(widget.rect.width.div_euclid(2_u32)).expect("width"));
    let y = widget
        .rect
        .y
        .saturating_add(i32::try_from(widget.rect.height.div_euclid(2_u32)).expect("height"));
    let event = Event::MouseButtonDown {
        timestamp: 0_u32,
        window_id: 0_u32,
        which: 0_u32,
        mouse_btn: MouseButton::Left,
        clicks: 1_u8,
        x,
        y,
    };
    events::dispatch_event(
        &event,
        &mut harness.state,
        &mut harness.ui,
        camera,
        &mut harness.movement,
        Some(&mut harness.authority),
    );
}
/// Stock Coracle has one cargo place, unlike the general two-place Longship
/// fixture. Never grow capacity from UI layout or invent a second empty button.
#[test]
fn stock_coracle_has_exactly_one_received_slot_and_one_capacity_tick() {
    let mut harness = loaded_fixture();
    let mut projection = harness.state.viewer.clone().expect("viewer");
    projection.units[0_usize].type_id = "UNIT_CATAMARAN".to_owned();
    projection.units[0_usize].facts["cargo_capacity"] = json!(1_u8);
    projection.units[0_usize].facts["max_movement"] = json!(200_i16);
    replace(&mut harness, projection);
    let ticks = transport::widgets(&harness.state, &harness.ui);
    assert_eq!(
        ticks
            .iter()
            .filter(|widget| widget.id.contains("CargoTick"))
            .count(),
        1_usize,
        "one original capacity tick, not hardcoded layout capacity"
    );
    assert!(
        transport::apply(&harness.state, &mut harness.ui, Action::Inspect),
        "original portrait opens Coracle cargo"
    );
    let widgets = transport::widgets(&harness.state, &harness.ui);
    assert!(
        widgets.iter().any(
            |widget| widget.id == "UnitSelectionDisplay.TransportSelect.Cargo0"
                && widget.intent.is_some()
        ),
        "one real carried unit"
    );
    assert!(
        !widgets.iter().any(|widget| widget
            .id
            .starts_with("UnitSelectionDisplay.TransportSelect.Cargo1")),
        "no fabricated second stock Coracle place"
    );
    no_commands(&harness);
}
/// Model replacement represents supplied authority, never simulates movement.
fn replace(harness: &mut Harness, projection: ServerProjection) {
    harness.state = GameState::from_server_projection(&projection, 1_u8, 1_u64);
    harness.state.popups.clear();
    harness.authority.session.projection = Some(projection);
}
/// Exact absence on a live bounded but inert sender; tests have no worker sockets.
fn no_commands(harness: &Harness) {
    assert_eq!(
        harness.jobs.as_ref().expect("inert jobs").try_recv(),
        Err(TryRecvError::Empty),
        "no hidden, duplicate or speculative command"
    );
}
/// Exact original key/lock/repeat identity, with no mutable-reference patterns.
fn native_key(code: Keycode, keymod: Mod, repeat: bool) -> Event {
    Event::KeyDown {
        timestamp: 0_u32,
        window_id: 0_u32,
        keycode: Some(code),
        scancode: None,
        keymod,
        repeat,
    }
}
/// Source lifecycle event is pure injected SDL data, not a real desktop mutation.
fn window(win_event: WindowEvent) -> Event {
    Event::Window {
        timestamp: 0_u32,
        window_id: 0_u32,
        win_event,
    }
}

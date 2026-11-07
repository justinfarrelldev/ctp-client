//! Army Manager semantic/native selection with an actual inert enqueue boundary.
use super::{Harness, MovementInputState, NetworkStatus, Outcome, fixture, management_input, sync};
use crate::gameplay::{
    model::UnitId,
    ui_model::management::{ManagerKind, army_tests},
};
use sdl2::{
    event::Event,
    keyboard::{Keycode, Mod},
};
use std::sync::mpsc::TryRecvError;

/// Identical keyboard and accessible original row activation updates local map
/// selection only; occupied switches/Close never group, rename or send a command.
#[test]
fn army_native_and_accessible_selection_remain_local_even_while_pending() {
    for keyboard in [false, true] {
        let mut harness = army_fixture();
        harness.state.network = NetworkStatus::Pending;
        let received = harness.state.viewer.clone();
        let units = harness.state.units.clone();
        let revision = harness.authority.session.revision();
        if keyboard {
            harness.ui.management.focused = Some("ArmiesList/alpha".to_owned());
            key(&mut harness, Keycode::SPACE);
        } else {
            let intent = harness
                .ui
                .management
                .activate_id("ArmiesList/alpha", &harness.state)
                .expect("actual source army row");
            management_input::apply(
                intent,
                &mut harness.state,
                &mut harness.ui,
                Some(&mut harness.authority),
            );
        }
        assert_eq!(
            harness.state.selected_unit,
            Some(UnitId::from_server_id("w1")),
            "source List callback selects a member of exact chosen army"
        );
        harness.ui.management.focused = Some("InArmyBox.Unit0".to_owned());
        key(&mut harness, Keycode::SPACE);
        assert!(
            harness
                .ui
                .management
                .widgets(&harness.state)
                .iter()
                .any(|widget| widget.id == "InArmyBox.Unit0" && widget.selected),
            "native Space toggles only the source switch"
        );
        key(&mut harness, Keycode::ESCAPE);
        assert!(
            harness.ui.management.view.is_none(),
            "ESC closes the original window, not game/session"
        );
        assert_eq!(
            harness.state.viewer, received,
            "no canonical membership/name/health mutation"
        );
        assert_eq!(
            harness.state.units, units,
            "local selection leaves all unit facts unchanged"
        );
        assert_eq!(
            (harness.state.network, harness.authority.session.revision()),
            (NetworkStatus::Pending, revision),
            "Pending isn't acknowledged by local input"
        );
        assert_eq!(
            harness.jobs.as_ref().expect("inert jobs").try_recv(),
            Err(TryRecvError::Empty),
            "no grouping, move, pass, rename or hidden command"
        );
    }
}

/// Current received removal cannot leave a selected clickable portrait bound to
/// a removed member or redirect a subsequent Space to the neighboring singleton.
#[test]
fn army_received_removal_clears_old_switch_without_rebinding_or_dispatch() {
    let mut harness = army_fixture();
    let intent = harness
        .ui
        .management
        .activate_id("ArmiesList/alpha", &harness.state)
        .expect("source row");
    management_input::apply(
        intent,
        &mut harness.state,
        &mut harness.ui,
        Some(&mut harness.authority),
    );
    harness.ui.management.focused = Some("InArmyBox.Unit0".to_owned());
    key(&mut harness, Keycode::SPACE);
    let mut receipt = harness
        .authority
        .session
        .projection
        .clone()
        .expect("received source");
    receipt.revision = 8_i64;
    receipt
        .units
        .retain(|unit| unit.facts["army_id"] != "alpha");
    sync::apply(
        &mut harness.authority,
        &mut harness.state,
        &mut harness.ui,
        &mut MovementInputState::default(),
        Outcome::Receipt(Box::new(receipt)),
    );
    let received = harness.state.viewer.clone();
    harness.ui.management.focused = Some("InArmyBox.Unit0".to_owned());
    key(&mut harness, Keycode::SPACE);
    assert!(
        !harness
            .ui
            .management
            .view
            .as_ref()
            .expect("still open")
            .selections
            .contains_key("army"),
        "no automatic next army"
    );
    assert!(
        harness
            .ui
            .management
            .widgets(&harness.state)
            .iter()
            .any(|widget| widget.id == "InArmyBox.Unit0"
                && widget.intent.is_none()
                && widget.node.field("army-unit-id").is_none()),
        "no ghost or new-neighbor binding"
    );
    assert_eq!(
        harness.state.viewer, received,
        "no changes after stale switch activation"
    );
    assert_eq!(
        harness.jobs.as_ref().expect("jobs").try_recv(),
        Err(TryRecvError::Empty),
        "no stale command"
    );
}

/// Reuse real bounded channels, never workers, sockets, services or file storage.
fn army_fixture() -> Harness {
    let mut harness = fixture();
    let (mut manager, mut state) = army_tests::fixture();
    assert!(
        state.select_unit(UnitId::from_server_id("solo")),
        "explicit selected singleton"
    );
    manager.open(ManagerKind::Army, &state, None);
    harness.authority.session.projection = state.viewer.clone();
    harness.state = state;
    harness.ui.management = manager;
    harness
}
/// Focused native event injection is semantic, never screen-coordinate clicking.
fn key(harness: &mut Harness, code: Keycode) {
    let event = Event::KeyDown {
        timestamp: 0_u32,
        window_id: 0_u32,
        keycode: Some(code),
        scancode: None,
        keymod: Mod::NOMOD,
        repeat: false,
    };
    assert!(
        management_input::consume(
            &event,
            &mut harness.state,
            &mut harness.ui,
            &mut harness.movement,
            Some(&mut harness.authority)
        ),
        "source modal owns native keyboard event"
    );
}

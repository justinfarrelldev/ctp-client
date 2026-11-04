//! Optional worker data must preserve actual delivery and UI authority semantics.
use super::{Outcome, workers::Delivery};
use crate::gameplay::{model::NetworkStatus, runtime::{MovementInputState, authority::state_from_authority_projection, prepared_display::{DisplayContext, Preparer, tests::{finish, wait_ready}}, sync, sync_ownership_tests::fixture}, ui_model::InGameUiModel};
use alloc::sync::Arc;
use core::sync::atomic::AtomicBool;
use std::sync::mpsc;

#[test]
fn prepared_delivery_keeps_ordered_receipts_distinct_from_coalesced_streams() {
    let context = DisplayContext { empire_count:1, seed:42 };
    let preparer = Preparer::start(context, Arc::new(AtomicBool::new(false))).expect("optional worker");
    let (sink, results) = mpsc::sync_channel(8);
    let delivery = Delivery::with_preparer(9, sink, Some(Arc::clone(&preparer)));
    let authority = fixture();
    let mut source = authority.session.projection.expect("complete source");
    source.revision = 10;
    delivery.stream(Box::new(source.clone()));
    source.revision = 11;
    delivery.stream(Box::new(source.clone()));
    assert!(results.try_recv().is_err(), "stream preparation cannot acknowledge an operation");
    let packet = match delivery.take_stream().expect("coalesced current model") {
        Outcome::PreparedSnapshot(packet) => packet,
        other => { finish(&preparer); assert!(matches!(other, Outcome::PreparedSnapshot(_)), "actual prepared production path"); return; }
    };
    assert_eq!(packet.projection().revision, 11, "newest original full stream state wins regardless of derived work");
    assert!(delivery.take_stream().is_none(), "main mailbox retains only one model");
    drop(packet);
    let mut cached_receipt = source;
    cached_receipt.revision = 9;
    // Exercise the real ordered publication seam without changing receipt identity.
    delivery.emit(Outcome::Receipt(Box::new(cached_receipt)));
    let receipt = results.recv().expect("ordered acknowledgement survives");
    assert!(matches!(receipt, Outcome::PreparedReceipt(acknowledgement) if acknowledgement.projection().revision==9), "old cached own receipt still acknowledges, never relabelled as stream");
    finish(&preparer);
}

#[test]
fn prepared_publication_matches_raw_with_current_roster_context_and_ui_policy() {
    for receipt in [false, true] {
        for changed_context in [false, true] {
        for scenario in 0_u8..7 {
            let mut authority = fixture();
            let original = authority.session.projection.clone().expect("initial actual viewer");
            authority.session.apply_projection(original.clone());
            let mut state = state_from_authority_projection(&authority, &original);
            state.network = NetworkStatus::Pending;
            state.filters.political_borders = false;
            let mut incoming = original;
            incoming.revision = 10;
            incoming.interface.players = None;
            incoming.interface.viewer_player_id = None;
            incoming.units[0].tile_id = "b".to_owned();
            incoming.interface.research.as_mut().expect("research").advances.push("ADVANCE_A".to_owned());
            match scenario {
                0 => {},
                1 => incoming.revision = 9,
                2 => incoming.revision = 8,
                3 => authority.session.projection.as_mut().expect("session").revision = 11,
                4 => state.viewer.as_mut().expect("display").revision = 12,
                5 => { state.network = NetworkStatus::Resynchronizing; state.width = 1; incoming.revision = 9; },
                _ => { incoming.interface.planning_status = "queued".to_owned(); incoming.units[0].tile_id = "a".to_owned(); incoming.interface.research.as_mut().expect("research").advances.clear(); },
            }
            let context = DisplayContext { empire_count:authority.empire_count, seed:if changed_context { 43 } else { authority.seed } };
            let preparer = Preparer::start(context, Arc::new(AtomicBool::new(false))).expect("optional worker");
            let packet = preparer.submit(incoming.clone());
            wait_ready(&packet);
            let ready_tiles = packet.ready_tile_identity_for_test().expect("actual worker allocation");
            let mut expected_authority = fixture();
            expected_authority.session = authority.session.clone();
            let mut expected_state = state.clone();
            let mut ui = InGameUiModel::default();
            let mut expected_ui = ui.clone();
            let mut movement = MovementInputState::default();
            let unit = state.units[0].clone();
            let target = crate::gameplay::model::MapPoint::new(2, 1);
            movement.actors.preview(&unit, target);
            movement.actors.remember(unit.id, &[target]);
            let mut expected_movement = movement.clone();
            let raw = if receipt { Outcome::Receipt(Box::new(incoming)) } else { Outcome::Snapshot(Box::new(incoming)) };
            sync::apply(&mut expected_authority, &mut expected_state, &mut expected_ui, &mut expected_movement, raw);
            let delivered = if receipt { Outcome::PreparedReceipt(Box::new(packet)) } else { Outcome::PreparedSnapshot(Box::new(packet)) };
            sync::apply(&mut authority, &mut state, &mut ui, &mut movement, delivered);
            finish(&preparer);
            if !changed_context && scenario == 0 {
                assert_eq!(state.tiles.as_ptr().addr(), ready_tiles, "ready ordinary publication moves the actual worker allocation; no UI reconstruction");
            }
            assert_eq!(state, expected_state, "ready material/context fallback preserves exact model including CURRENT legacy roster");
            assert_eq!(authority.session, expected_authority.session, "full original session/response retained");
            assert_eq!(ui, expected_ui, "research/selection/queued/receipt UI authority unchanged");
            assert_eq!(movement, expected_movement, "actual movement/clocks are still UI-owned");
        }
        }
    }
}

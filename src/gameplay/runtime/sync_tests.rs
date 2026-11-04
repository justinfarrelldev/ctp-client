//! UI-thread handoff tests inject outcomes, never sockets or filesystem effects.
use super::{
    MovementInputState, RuntimeAuthority, network::Outcome, state_from_authority_projection, sync,
};
use crate::gameplay::{
    model::NetworkStatus,
    server::{ServerClient, ServerConfig, ServerGameplaySession, ServerProjection},
    ui_model::InGameUiModel,
};
use serde_json::json;

/// In-memory session; its unused transport is never contacted.
fn fixture() -> RuntimeAuthority {
    let projection:ServerProjection=serde_json::from_value(json!({"revision":9_i64,"turn":1_u32,"world":{"min_x":0_u16,"min_y":0_u16,"width":20_u16,"height":12_u16},"tiles":[]})).expect("viewer fixture");
    RuntimeAuthority {
        client: ServerClient::from_config(&ServerConfig {
            base_url: "http://127.0.0.1:1".to_owned(),
            required: true,
        })
        .expect("parse only; no network"),
        session: ServerGameplaySession {
            roster:crate::gameplay::server::roster::PlayerRoster::default(),
            game_id: 1,
            session_id: 2,
            account_id: 3,
            projection: Some(projection),
        },
        empire_count: 1,
        seed: 1,
        io: None,
    }
}
/// Equal revisions alone do not prove equal facts, but an exact own acknowledgement
/// must not reconstruct an already admitted render world or re-run its selection.
#[test]
fn identical_receipt_acknowledges_without_reconstructing_display() {
    let mut authority = fixture();
    let projection = authority.session.projection.clone().expect("initial viewer");
    let mut state = state_from_authority_projection(&authority, &projection);
    state.network = NetworkStatus::Pending;
    let allocation = state.tiles.as_ptr();
    let mut ui = InGameUiModel::default();
    let mut movement = MovementInputState::default();
    sync::apply(
        &mut authority,
        &mut state,
        &mut ui,
        &mut movement,
        Outcome::Receipt(Box::new(projection)),
    );
    assert_eq!(state.network, NetworkStatus::Ready, "only our receipt acknowledges Pending");
    assert_eq!(state.tiles.as_ptr(), allocation, "identical admitted facts reuse the existing render allocation");
    assert!(ui.status_text.is_empty(), "ordinary acknowledgement is not queued or recovering");
}

/// A same-revision receipt can contain changed public or owner-private facts.
#[test]
fn changed_same_revision_receipts_replace_complete_display() {
    for private_change in [false, true] {
        let mut authority = fixture();
        let initial = authority.session.projection.clone().expect("initial viewer");
        let mut state = state_from_authority_projection(&authority, &initial);
        state.network = NetworkStatus::Pending;
        let allocation = state.tiles.as_ptr();
        let mut changed = initial;
        if private_change {
            changed.interface.planning_status = "queued".to_owned();
        } else {
            changed.turn = 2;
        }
        let mut ui = InGameUiModel::default();
        sync::apply(
            &mut authority,
            &mut state,
            &mut ui,
            &mut MovementInputState::default(),
            Outcome::Receipt(Box::new(changed.clone())),
        );
        assert_ne!(state.tiles.as_ptr(), allocation, "changed facts require full reconstruction");
        assert_eq!(state.viewer.as_ref(), Some(&changed), "all current display facts are replaced");
        assert_eq!(authority.session.projection.as_ref(), Some(&changed), "session and display agree exactly");
        assert_eq!(state.network, NetworkStatus::Ready, "own receipt acknowledges");
        assert_eq!(ui.status_text.contains("queued"), private_change, "queued intent is not execution");
    }
}

/// Complete equality includes the far end of a populated 9,800-cell projection.
#[test]
fn large_receipt_reuse_does_not_ignore_late_observed_facts() {
    let mut authority = fixture();
    let tiles: Vec<_> = (0_u16..70_u16).flat_map(|y| {
        (0_u16..140_u16).map(move |x| json!({"id":format!("tile-{x}-{y}"),"x":x,"y":y,"terrain":"plains"}))
    }).collect();
    let projection: ServerProjection = serde_json::from_value(json!({
        "revision":9_i64,"turn":1_u32,
        "world":{"min_x":0_u16,"min_y":0_u16,"width":140_u16,"height":70_u16},"tiles":tiles,
    })).expect("populated viewer fixture");
    authority.session.apply_projection(projection.clone());
    let mut state = state_from_authority_projection(&authority, &projection);
    state.network = NetworkStatus::Pending;
    let allocation = state.tiles.as_ptr();
    let mut ui = InGameUiModel::default();
    let mut movement = MovementInputState::default();
    sync::apply(&mut authority, &mut state, &mut ui, &mut movement, Outcome::Receipt(Box::new(projection.clone())));
    assert_eq!(state.tiles.len(), 9_800, "all cells are represented");
    assert_eq!(state.tiles.as_ptr(), allocation, "exact large receipt does not rebuild");
    let mut changed = projection;
    changed.tiles.last_mut().expect("last observed tile").stale = true;
    state.network = NetworkStatus::Pending;
    sync::apply(&mut authority, &mut state, &mut ui, &mut movement, Outcome::Receipt(Box::new(changed.clone())));
    assert_ne!(state.tiles.as_ptr(), allocation, "same revision does not hide a changed late tile");
    assert_eq!(state.viewer.as_ref(), Some(&changed), "complete changed observation reaches the display");
}

/// Recovery and missing/divergent admission roots cannot take the fast path.
#[test]
fn identical_receipt_still_repairs_recovery_and_missing_authority() {
    for boundary in 0_u8..5_u8 {
        let mut authority = fixture();
        let projection = authority.session.projection.clone().expect("initial viewer");
        let mut state = state_from_authority_projection(&authority, &projection);
        state.network = NetworkStatus::Pending;
        match boundary {
            0 => {
                state.network = NetworkStatus::Resynchronizing;
                state.width = 1;
            }
            1 => state.viewer = None,
            2 => authority.session.projection = None,
            3 => state.viewer.as_mut().expect("viewer").interface.planning_status = "queued".to_owned(),
            _ => authority.session.projection.as_mut().expect("session").interface.planning_status = "queued".to_owned(),
        }
        let allocation = state.tiles.as_ptr();
        sync::apply(
            &mut authority,
            &mut state,
            &mut InGameUiModel::default(),
            &mut MovementInputState::default(),
            Outcome::Receipt(Box::new(projection.clone())),
        );
        assert_ne!(state.tiles.as_ptr(), allocation, "boundary {boundary} requires reconstruction");
        assert_eq!(state.width, 20, "complete reconstruction repairs display bounds");
        assert_eq!(state.network, NetworkStatus::Ready, "own recovery receipt acknowledges");
        assert_eq!(state.viewer.as_ref(), Some(&projection), "complete display is restored");
        assert_eq!(authority.session.projection.as_ref(), Some(&projection), "complete session is restored");
    }
}

/// Streamed queued facts do not acknowledge; the later identical receipt does.
#[test]
fn streamed_queued_receipt_acknowledges_without_second_reconstruction() {
    let mut authority = fixture();
    let mut state = state_from_authority_projection(
        &authority,
        authority.session.projection.as_ref().expect("initial viewer"),
    );
    state.network = NetworkStatus::Pending;
    let mut queued = authority.session.projection.clone().expect("viewer");
    queued.revision = 10;
    queued.interface.planning_status = "queued".to_owned();
    let mut ui = InGameUiModel::default();
    let mut movement = MovementInputState::default();
    sync::apply(&mut authority, &mut state, &mut ui, &mut movement, Outcome::Snapshot(Box::new(queued.clone())));
    assert_eq!(state.network, NetworkStatus::Pending, "streamed facts are not our acknowledgement");
    let allocation = state.tiles.as_ptr();
    sync::apply(&mut authority, &mut state, &mut ui, &mut movement, Outcome::Receipt(Box::new(queued)));
    assert_eq!(state.tiles.as_ptr(), allocation, "receipt reuses the streamed world");
    assert_eq!(state.network, NetworkStatus::Ready, "own acknowledgement releases Pending");
    assert_eq!(ui.status_text, "Order queued. End Turn to close planning.", "acknowledged intent is not execution");
    assert!(state.units.is_empty(), "no fabricated gameplay effects");
}

#[test]
fn background_reads_cannot_release_pending_and_old_receipts_cannot_regress() {
    let mut authority = fixture();
    let mut state = state_from_authority_projection(
        &authority,
        authority
            .session
            .projection
            .as_ref()
            .expect("initial viewer"),
    );
    state.network = NetworkStatus::Pending;
    let mut ui = InGameUiModel::default();
    let mut movement = MovementInputState::default();
    let mut next = authority.session.projection.clone().expect("viewer");
    next.revision = 10;
    sync::apply(
        &mut authority,
        &mut state,
        &mut ui,
        &mut movement,
        Outcome::Snapshot(Box::new(next)),
    );
    assert_eq!(
        state.network,
        NetworkStatus::Pending,
        "background reads do not acknowledge our operation"
    );
    assert_eq!(
        state.viewer.as_ref().expect("viewer").revision,
        10,
        "newer complete data replaces authority"
    );
    sync::apply(
        &mut authority,
        &mut state,
        &mut ui,
        &mut movement,
        Outcome::Receipt(Box::new(ServerProjection {
            revision: 9,
            turn: 1,
            ..ServerProjection::default()
        })),
    );
    assert_eq!(
        state.network,
        NetworkStatus::Ready,
        "own receipt closes pending state even if superseded"
    );
    assert_eq!(
        state.viewer.as_ref().expect("viewer").revision,
        10,
        "old cached acknowledgement cannot undo newer state"
    );
}
#[test]
fn recovery_replaces_same_revision_completely_and_queued_is_not_completed_movement() {
    let mut authority = fixture();
    let mut state = state_from_authority_projection(
        &authority,
        authority.session.projection.as_ref().expect("viewer"),
    );
    let mut ui = InGameUiModel::default();
    let mut movement = MovementInputState::default();
    sync::apply(
        &mut authority,
        &mut state,
        &mut ui,
        &mut movement,
        Outcome::Recovering("lost response".to_owned()),
    );
    assert_eq!(
        state.network,
        NetworkStatus::Resynchronizing,
        "explicit rollback/recovery state"
    );
    state.width = 1;
    let current = authority
        .session
        .projection
        .clone()
        .expect("complete authoritative viewer");
    sync::apply(
        &mut authority,
        &mut state,
        &mut ui,
        &mut movement,
        Outcome::Snapshot(Box::new(current.clone())),
    );
    assert_eq!(
        state.width, 20,
        "even same-revision recovery must replace the complete model"
    );
    assert_eq!(
        state.network,
        NetworkStatus::Ready,
        "safe current read releases recovery"
    );
    let mut queued = current;
    queued.revision = 10;
    queued.interface.planning_status = "queued".to_owned();
    sync::apply(
        &mut authority,
        &mut state,
        &mut ui,
        &mut movement,
        Outcome::Receipt(Box::new(queued)),
    );
    assert!(
        ui.status_text.contains("queued"),
        "acknowledged intent is visibly distinct from execution"
    );
    assert!(
        state.units.is_empty(),
        "queued receipt never invents unit movement"
    );
}

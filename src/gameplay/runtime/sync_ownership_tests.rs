//! Owned UI-model transfer must match the former clone-and-replace publication.
use super::{MovementInputState, RuntimeAuthority, authority::{replace_and_take_previous, state_from_authority_projection}};
use crate::gameplay::{model::{GameState, NetworkStatus}, server::{ServerClient, ServerConfig, ServerGameplaySession, ServerProjection}, ui_model::InGameUiModel};
use serde_json::json;

mod legacy;

/// Complete viewer data with real ownership and a current active research target.
pub(super) fn fixture() -> RuntimeAuthority {
    let projection: ServerProjection = serde_json::from_value(json!({
        "revision":9_i64,"turn":1_u32,
        "world":{"min_x":0_u16,"min_y":0_u16,"width":140_u16,"height":70_u16},
        "viewer_player_id":"account-3",
        "players":[{"id":"account-3","nation_id":"n3","color_index":1_u8}],
        "tiles":[{"id":"a","x":1_u16,"y":1_u16,"terrain":"plains"},{"id":"b","x":2_u16,"y":1_u16,"terrain":"plains"}],
        "units":[{"id":"owned","owner_id":"account-3","tile_id":"a","movement":2_i16,"max_movement":2_i16}],
        "research":{"target_id":"ADVANCE_A","available":["ADVANCE_A","ADVANCE_B"],"advances":[]}
    })).expect("complete viewer fixture");
    RuntimeAuthority {
        client: ServerClient::from_config(&ServerConfig { base_url:"http://127.0.0.1:1".to_owned(), required:true }).expect("unused endpoint, no IO"),
        session: ServerGameplaySession { game_id:1, session_id:2, account_id:3, projection:Some(projection), roster:crate::gameplay::server::roster::PlayerRoster::default() },
        empire_count:1, seed:42, io:None,
    }
}

/// The previous model is transferred, not copied, while the next model is separate.
#[test]
fn owned_replacement_moves_the_actual_9800_cell_previous_allocation() {
    let authority = fixture();
    let mut incoming = authority.session.projection.clone().expect("current projection");
    let mut state = state_from_authority_projection(&authority, &incoming);
    state.network = NetworkStatus::Pending;
    state.filters.political_borders = false;
    let expected_previous = state.clone();
    let old_tiles = state.tiles.as_ptr();
    let old_projection = state.viewer.as_ref().expect("current viewer").tiles.as_ptr();
    incoming.revision = 10;
    let previous = replace_and_take_previous(&authority, &mut state, &incoming).expect("new complete projection");
    assert_eq!(previous.tiles.len(), 9_800, "large actual owned display");
    assert_eq!(previous.tiles.as_ptr(), old_tiles, "handoff must move the original display allocation, not clone a whole world");
    assert_eq!(previous.viewer.as_ref().expect("previous viewer").tiles.as_ptr(), old_projection, "nested old viewer ownership is transferred too");
    assert_eq!(previous, expected_previous, "all previous facts and UI preferences remain exact");
    assert_ne!(state.tiles.as_ptr(), old_tiles, "new and previous worlds remain independent owned models");
    assert_eq!(state.viewer.as_ref(), Some(&incoming), "complete new received authority is displayed");
    assert!(!state.filters.political_borders, "current local preference survives replacement");
}

/// Refused stale publication does not consume the model or change any display fact.
#[test]
fn owned_replacement_keeps_stale_display_guard_and_current_roots() {
    let authority = fixture();
    let mut incoming = authority.session.projection.clone().expect("current projection");
    let mut state = state_from_authority_projection(&authority, &incoming);
    let original = state.clone();
    let allocation = state.tiles.as_ptr();
    incoming.revision = 8;
    assert!(replace_and_take_previous(&authority, &mut state, &incoming).is_none(), "stale model never yields an admission/ownership token");
    assert_eq!(state.tiles.as_ptr(), allocation, "stale publication keeps original ownership");
    assert_eq!(state, original, "monotonic refusal changes no model prefix");
}

/// Independent old publication oracle includes same-state rollback and UI observers.
#[test]
fn owned_handoff_matches_old_receipt_snapshot_and_observer_states() {
    for receipt in [false, true] {
        for scenario in 0_u8..9 {
            let mut authority = fixture();
            let mut incoming = authority.session.projection.clone().expect("current viewer");
            let mut state = state_from_authority_projection(&authority, &incoming);
            state.network = NetworkStatus::Pending;
            state.filters.political_borders = false;
            let mut ui = InGameUiModel { status_text:"pending local status".to_owned(), ..InGameUiModel::default() };
            let mut movement = MovementInputState::default();
            let unit = state.units[0].clone();
            let target = crate::gameplay::model::MapPoint::new(2, 1);
            movement.actors.preview(&unit, target);
            movement.actors.remember(unit.id, &[target]);
            incoming.revision = 10;
            incoming.units[0].tile_id = "b".to_owned();
            incoming.interface.research.as_mut().expect("research").advances.push("ADVANCE_A".to_owned());
            match scenario {
                0 => {},
                1 => incoming.revision = 9,
                2 => { state.network = NetworkStatus::Resynchronizing; state.width = 1; incoming.revision = 9; },
                3 => authority.session.projection.as_mut().expect("session").revision = 11,
                4 => state.viewer.as_mut().expect("display").revision = 12,
                5 => incoming.revision = 8,
                6 => state.viewer = None,
                7 => incoming.units[0].owner_id = "foreign-current".to_owned(),
                _ => { incoming.interface.planning_status = "queued".to_owned(); incoming.units[0].tile_id = "a".to_owned(); },
            }
            let mut expected_authority = fixture();
            expected_authority.session = authority.session.clone();
            let mut expected_state = state.clone();
            let mut expected_ui = ui.clone();
            let mut expected_movement = movement.clone();
            legacy::apply_data(&mut expected_authority, &mut expected_state, &mut expected_ui, &mut expected_movement, incoming.clone(), receipt);
            let outcome = if receipt { super::network::Outcome::Receipt(Box::new(incoming)) } else { super::network::Outcome::Snapshot(Box::new(incoming)) };
            super::sync::apply(&mut authority, &mut state, &mut ui, &mut movement, outcome);
            assert_eq!(state, expected_state, "complete model receipt {receipt} scenario {scenario}");
            assert_eq!(authority.session, expected_authority.session, "exact viewer/roster/session publication");
            assert_eq!(ui, expected_ui, "all selection/research/queued/recovery UI facts");
            assert_eq!(movement, expected_movement, "actual actor/provisional/request rollback and clocks");
        }
    }
}


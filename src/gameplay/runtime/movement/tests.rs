//! Movement pathing tests derived from the original CTP2 selected-item flow.

use super::{MovementInputState, begin_or_activate_unit_drag};
use crate::gameplay::model::{FogState, GameState, MapPoint, TerrainKind};

#[test]
fn hover_preview_recomputes_path_without_creating_submittable_drag() {
    let mut state = GameState::new(24, 18, 1, 93);
    state.popups.clear();
    make_world_passable(&mut state);
    let selected = state
        .selected_unit()
        .expect("generated state should select a human unit")
        .clone();
    let target = selected
        .position
        .offset(1, 1, state.width, state.height)
        .expect("target should be in bounds");
    let mut movement = MovementInputState::default();

    assert!(
        begin_or_activate_unit_drag(&mut state, &mut movement, selected.position),
        "clicking the selected unit should activate it"
    );
    assert_eq!(
        movement.finish_drag(),
        None,
        "activation click released on the origin should not submit movement"
    );

    movement.preview_path_to(&state, target);

    assert_eq!(
        movement.planned_path(),
        &[target],
        "hovering after activation should draw the same source-style legal path as CTP2"
    );
    assert_eq!(
        movement.finish_drag(),
        None,
        "hover previews must not become drag submissions"
    );
}

#[test]
fn computed_path_routes_around_impassable_direct_tile() {
    let mut state = GameState::new(24, 18, 1, 94);
    state.popups.clear();
    make_world_passable(&mut state);
    let selected = state
        .selected_unit()
        .expect("generated state should select a human unit")
        .clone();
    let blocker = selected
        .position
        .offset(1, 0, state.width, state.height)
        .expect("blocker should be in bounds");
    let target = selected
        .position
        .offset(2, 0, state.width, state.height)
        .expect("target should be in bounds");
    set_terrain(&mut state, blocker, TerrainKind::Water);
    let mut movement = MovementInputState::default();

    assert!(
        begin_or_activate_unit_drag(&mut state, &mut movement, selected.position),
        "clicking the selected unit should activate it"
    );
    movement.extend_drag_to(&state, target);

    assert!(
        !movement.planned_path().is_empty(),
        "source-aligned pathing should find a legal route instead of clearing the path"
    );
    assert_eq!(
        movement.planned_path().last().copied(),
        Some(target),
        "the computed path should still reach the cursor destination"
    );
    assert!(
        !movement.planned_path().contains(&blocker),
        "the computed path must route around impassable water"
    );
}

#[test]
fn invalid_destination_keeps_bad_path_for_stop_feedback_without_submission() {
    let mut state = GameState::new(24, 18, 1, 95);
    state.popups.clear();
    make_world_passable(&mut state);
    let selected = state
        .selected_unit()
        .expect("generated state should select a human unit")
        .clone();
    let blocked_target = selected
        .position
        .offset(1, 0, state.width, state.height)
        .expect("blocked target should be in bounds");
    set_terrain(&mut state, blocked_target, TerrainKind::Water);
    let mut movement = MovementInputState::default();

    assert!(
        begin_or_activate_unit_drag(&mut state, &mut movement, selected.position),
        "clicking the selected unit should activate it"
    );
    movement.extend_drag_to(&state, blocked_target);

    assert!(
        movement.planned_path().is_empty(),
        "invalid destinations should not produce a legal move path"
    );
    assert_eq!(
        movement.planned_bad_path(),
        &[blocked_target],
        "invalid destinations should retain a red stop-feedback leg like CTP2 DrawLegalMove"
    );
    assert_eq!(
        movement.finish_drag(),
        None,
        "invalid stop-feedback paths must never submit movement"
    );
}

#[test]
fn hidden_frontier_tiles_remain_submittable_for_exploration() {
    let mut state = GameState::new(24, 18, 1, 97);
    state.popups.clear();
    make_world_passable(&mut state);
    let selected = state
        .selected_unit()
        .expect("generated state should select a human unit")
        .clone();
    let hidden_target = selected
        .position
        .offset(1, 0, state.width, state.height)
        .expect("hidden target should be in bounds");
    set_fog(&mut state, hidden_target, FogState::Hidden);
    let mut movement = MovementInputState::default();

    assert!(
        begin_or_activate_unit_drag(&mut state, &mut movement, selected.position),
        "clicking the selected unit should activate it"
    );
    movement.extend_drag_to(&state, hidden_target);

    assert_eq!(
        movement.planned_path(),
        &[hidden_target],
        "frontier/exploration tiles should remain valid movement destinations"
    );
    assert!(
        movement.planned_bad_path().is_empty(),
        "frontier/exploration movement should not show stop feedback"
    );
    assert_eq!(
        movement.finish_drag(),
        Some((selected.id, vec![hidden_target])),
        "frontier/exploration paths should submit to the authoritative server"
    );
}

/// Makes every tile visible grassland for deterministic pathing tests.
fn make_world_passable(state: &mut GameState) {
    for tile in &mut state.tiles {
        tile.terrain = TerrainKind::Grassland;
        tile.fog = FogState::Visible;
    }
}

/// Sets terrain at a generated map point.
fn set_terrain(state: &mut GameState, point: MapPoint, terrain: TerrainKind) {
    let tile = tile_mut(state, point);
    tile.terrain = terrain;
}

/// Sets fog at a generated map point.
fn set_fog(state: &mut GameState, point: MapPoint, fog: FogState) {
    let tile = tile_mut(state, point);
    tile.fog = fog;
}

/// Returns a mutable tile for a generated map point.
fn tile_mut(state: &mut GameState, point: MapPoint) -> &mut crate::gameplay::model::MapTile {
    let index = usize::from(point.y)
        .checked_mul(usize::from(state.width))
        .and_then(|row| row.checked_add(usize::from(point.x)))
        .expect("test map point should fit in usize");
    state
        .tiles
        .get_mut(index)
        .expect("test map point should address a generated tile")
}

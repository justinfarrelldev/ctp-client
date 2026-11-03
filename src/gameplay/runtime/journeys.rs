//! Viewer-authorized destination intents and presentation-only path geometry.
use crate::gameplay::model::{GameState, MapPoint, UnitId};
use serde_json::{Value, json};

/// Selects retained/current-turn/adjacent exploration without guessing tile IDs.
pub(super) fn request(
    state: &GameState,
    unit_id: UnitId,
    path: &[MapPoint],
) -> Option<(&'static str, Value)> {
    let viewer = state.viewer.as_ref()?;
    let source = viewer
        .units
        .iter()
        .find(|unit| UnitId::from_server_id(&unit.id) == unit_id)?;
    let target = *path.last()?;
    let coordinate = json!({"unit_id":source.id,"target_x":target.x,"target_y":target.y});
    if viewer.interface.supports("retained_movement_orders")
        && crate::gameplay::server::commands::valid(viewer, "set-movement-order", &coordinate)
    {
        return Some(("set-movement-order", coordinate));
    }
    if path.len() == 1 && crate::gameplay::server::commands::valid(viewer, "move", &coordinate) {
        return Some(("move", coordinate));
    }
    if viewer.interface.contract.is_some()
        && !viewer
            .interface
            .legal_actions
            .iter()
            .any(|action| action.route == "move" && action.entity_id == source.id)
    {
        return None;
    }
    let ids = super::authority::server_tile_ids_for_path(Some(viewer), path)?;
    Some(("move", json!({"unit_id":source.id,"path":ids})))
}

/* Released ctp2_source/ctp2_code/ui/aui_ctp2/SelItem.cpp::SetDrawablePathDest
 * and gfx/spritesys/action.cpp::Action::GetPosition use
 * wrapped neighbor legs. Server engine/topology.go::TileDelta and movement_route.go
 * normalize route neighbors. Our line is only public destination geometry, not
 * a route quote or a promise that the server will traverse these cells.
 */
/// Shortest wrapped intent geometry, excluding origin; no terrain is consulted.
pub(super) fn world_line(state: &GameState, origin: MapPoint, target: MapPoint) -> Vec<MapPoint> {
    let Some(topology) = crate::gameplay::model::topology::Topology::from_state(state) else { return Vec::new(); };
    let (dx, dy) = topology.delta(origin, target);
    let steps = dx.unsigned_abs().max(dy.unsigned_abs());
    let mut path = Vec::new();
    let mut point = origin;
    for _ in 0_u32..steps {
        let (remaining_x, remaining_y) = topology.delta(point, target);
        let Some(next) = topology.offset(point, i16::try_from(remaining_x.signum()).unwrap_or(0_i16), i16::try_from(remaining_y.signum()).unwrap_or(0_i16)) else { break; };
        path.push(next);
        point = next;
    }
    path
}

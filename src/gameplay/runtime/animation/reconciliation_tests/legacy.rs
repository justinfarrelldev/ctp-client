//! Frozen pre-index presentation scans; do not share optimized lookup/body helpers.
use super::super::{ActorAnimations, ConfirmedMotion};
use crate::gameplay::model::{GameState, MapPoint, PlayerId, Unit, UnitId};

/// Former complete reconciliation, including repeated pruning through confirm.
pub(super) fn reconcile(actors: &mut ActorAnimations, before: &GameState, after: &GameState) {
    let mut requested = core::mem::take(&mut actors.requested);
    actors.rollback();
    actors.motions.retain(|id, _| after.units.iter().any(|unit| unit.id == *id && unit.alive));
    for unit in before.units.iter().filter(|unit| unit.owner == PlayerId::Human) {
        if let Some(next) = after.units.iter().find(|next| next.id == unit.id && next.owner == unit.owner) {
            if unit.position != next.position {
                let retained = before.viewer.iter().chain(after.viewer.iter()).flat_map(|viewer| &viewer.interface.movement_orders).any(|order| {
                    UnitId::from_server_id(&order.unit_id) == unit.id || order.unit_ids.iter().any(|member| UnitId::from_server_id(member) == unit.id)
                });
                let path = requested.remove(&unit.id).or_else(|| retained.then(|| crate::gameplay::runtime::journeys::world_line(after, unit.position, next.position)));
                if let Some(path) = path {
                    confirm(actors, core::slice::from_ref(unit), after, &path);
                } else {
                    actors.motions.remove(&unit.id);
                }
            }
        }
    }
}

/// Former exact prefix body and FIRST-live same-owner scan, independent of new code.
pub(super) fn confirm(actors: &mut ActorAnimations, before: &[Unit], after: &GameState, path: &[MapPoint]) {
    actors.motions.retain(|id, _| after.units.iter().any(|unit| unit.alive && unit.id == *id));
    for old in before.iter().filter(|unit| unit.alive) {
        let Some(next) = after.units.iter().find(|unit| unit.alive && unit.id == old.id && unit.owner == old.owner) else { continue; };
        if old.position == next.position { continue; }
        let Some(endpoint) = path.iter().position(|point| *point == next.position) else { continue; };
        let mut points = vec![old.position];
        for point in path.iter().take(endpoint.saturating_add(1)) {
            if points.last().is_some_and(|last| crate::gameplay::model::topology::Topology::from_state(after).is_none_or(|topology| topology.distance(*last, *point) != 1_u16)) { break; }
            points.push(*point);
        }
        if points.last().copied() == Some(next.position) {
            actors.motions.insert(old.id, ConfirmedMotion { points, started: actors.now_ms, pending_start: true, sampled_duration:core::cell::Cell::new(0_u64) });
        }
    }
}

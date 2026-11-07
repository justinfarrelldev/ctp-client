//! Local exclusive map selection; eligibility consumes only received own-unit facts.
use super::{City, CityId, FogState, GameState, PlayerId, Unit, UnitId, UnitOrder};

/* Released ctp2_source/ctp2_code/ui/aui_ctp2/SelItem.cpp::
 * SetSelectCity -> SetSelectUnit changes SELECT_TYPE_LOCAL_CITY, separately
 * retaining the last army identity. This client uses exclusive optional IDs;
 * manager/panel city history remains independent in InGameUiModel. Only a
 * fresh owned observation can become an actionable map selection; remembered
 * or foreign cities remain read-only context, never local city authority.
 */
/// Returns a fresh owned city eligible for map selection/reticle rendering.
#[must_use]
pub fn selectable_city(state: &GameState, id: CityId) -> Option<&City> {
    state.cities.iter().find(|city| {
        city.id == id
            && city.owner == PlayerId::Human
            && state
                .tile(city.position)
                .is_some_and(|tile| tile.fog == FogState::Visible)
            && state.viewer.as_ref().is_none_or(|viewer| {
                viewer
                    .cities
                    .iter()
                    .any(|source| CityId::from_server_id(&source.id) == id && !source.stale)
            })
    })
}

/// Selects the exact current owned city without issuing any gameplay order.
pub fn select_city(state: &mut GameState, id: CityId) -> bool {
    if selectable_city(state, id).is_none() {
        return false;
    }
    state.selected_city = Some(id);
    state.selected_unit = None;
    true
}

/* Released ui/aui_ctp2/SelItem.cpp::{DidKeyboardMove,DirectorUnitSelection,
 * NextUnmovedUnit,CanAutoSelect}: defer automatic selection until movement
 * completes; skip sleeping/entrenched/ordered/nonmoving armies and prefer
 * first movers. User-requested difference: hand off after ANY actual move,
 * even with movement left; no camera recenter or automatic turn submission.
 * Server internal/gameplay/visibility/visibility.go::{UnitProjection,Projection}
 * exposes first_move/fortified/asleep/transport_id/army_id and movement_orders.
 * Use exact received facts, not local simulation of orders or army turns.
 * An unchanged/queued/rejected destination, especially an exhausted unit's
 * extra order, cannot trigger this transition. Exclude the moved army so a
 * second portrait in the same stack cannot masquerade as the next army.
 */
/// Hands off once after confirmed displacement of the currently selected mover.
pub fn select_after_movement(state: &mut GameState, before: &Unit) {
    if state.selected_unit != Some(before.id)
        || before.movement_points <= 0_i16
        || !state
            .units
            .iter()
            .any(|unit| unit.id == before.id && unit.position != before.position)
    {
        return;
    }
    let start = state
        .units
        .iter()
        .position(|unit| unit.id == before.id)
        .map_or(0_usize, |index| index.saturating_add(1_usize));
    state.selected_unit = next_needing_orders(state, start, Some(before.id));
    state.selected_city = None;
}

/* Released ctp2_source/ctp2_code/ui/aui_ctp2/SelItem.cpp::NextUnmovedUnit,
 * CanAutoSelect and DirectorUnitSelection prefer first movers and skip armies
 * with sleep/entrench/transport/orders. This shares movement-handoff eligibility.
 * New-turn cycling from the current identity (including a sole eligible unit)
 * is the user's requested policy, not the source's visibility/cycle heuristic.
 * Server internal/gameplay/visibility/visibility.go::{UnitProjection,Projection}
 * supplies stance, first_move, army membership and retained movement_orders;
 * none of these facts are executed or inferred by the client.
 */
/// Selects the next orderable owned unit from received new-turn facts, or none.
pub fn select_for_new_turn(state: &mut GameState) {
    select_next_needing_orders(state);
}

/* Released ui/aui_ctp2/SelItem.cpp::NextUnmovedUnit/CanAutoSelect is also the
 * explicit UnitControlPanel::NextUnitButtonActionCallback fallback when no army
 * is selected (SelectedUnit sets MULTIPLE_SELECTION). Share received eligibility;
 * this manual view action does not advance a turn or execute an order.
 */
/// Selects one currently orderable own map unit for explicit manual navigation.
pub fn select_next_needing_orders(state:&mut GameState) {
    let start = state.units.iter().position(|unit| Some(unit.id) == state.selected_unit)
        .map_or(0_usize, |index| index.saturating_add(1_usize));
    state.selected_unit = next_needing_orders(state, start, None);
    state.selected_city = None;
}

/// Cycles eligible units with stable first-move priority and optional moved-army exclusion.
fn next_needing_orders(state: &GameState, start: usize, excluded: Option<UnitId>) -> Option<UnitId> {
    let moved_army = excluded.and_then(|id| source_unit(state, id))
        .and_then(|source| source.facts["army_id"].as_str())
        .filter(|id| !id.is_empty());
    state.units[start..]
        .iter()
        .chain(state.units[..start].iter())
        .filter(|unit| {
            Some(unit.id) != excluded
                && needs_orders(state, unit)
                && moved_army.is_none_or(|army| {
                    source_unit(state, unit.id).and_then(|source| source.facts["army_id"].as_str())
                        != Some(army)
                })
        })
        .min_by_key(|unit| {
            // Unknown legacy first_move is neither proven unmoved nor proven moved.
            match source_unit(state, unit.id)
                .and_then(|source| source.facts["first_move"].as_bool())
            {
                Some(true) => 0_u8,
                None => 1_u8,
                Some(false) => 2_u8,
            }
        })
        .map(|unit| unit.id)
}

/// Exact owner-private source unit, never coordinate-based rebinding.
fn source_unit(
    state: &GameState,
    id: UnitId,
) -> Option<&crate::gameplay::server::ServerUnitProjection> {
    state
        .viewer
        .as_ref()?
        .units
        .iter()
        .find(|source| UnitId::from_server_id(&source.id) == id)
}

/// Received order/stance/mobility eligibility for automatic selection only.
fn needs_orders(state: &GameState, unit: &Unit) -> bool {
    if !unit.alive
        || unit.owner != PlayerId::Human
        || unit.movement_points <= 0_i16
        || unit.order != UnitOrder::None
    {
        return false;
    }
    let Some(source) = source_unit(state, unit.id) else {
        return !state.authoritative;
    };
    !["asleep", "fortified"]
        .iter()
        .any(|key| source.facts[key].as_bool() == Some(true))
        && source.facts["transport_id"]
            .as_str()
            .is_none_or(str::is_empty)
        && state.viewer.as_ref().is_none_or(|viewer| {
            !viewer.interface.movement_orders.iter().any(|order| {
                order.unit_id == source.id
                    || order.unit_ids.contains(&source.id)
                    || (!order.army_id.is_empty()
                        && source.facts["army_id"].as_str() == Some(order.army_id.as_str()))
            })
        })
}

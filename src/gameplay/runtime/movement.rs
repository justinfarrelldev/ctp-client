//! CTP2-style unit activation and source-aligned path input state.

extern crate alloc;

use alloc::collections::BinaryHeap;
use alloc::vec::Vec;
use core::cmp::Reverse;

use super::super::model::{GameState, MapPoint, PlayerId, UnitId};

/// Frame-exact actor selection and non-reversing traveling-glyph gestures.
#[cfg(test)]
mod actor_tests;
/// Source-pose pointer selection, distinct from explicit semantic unit activation.
mod pointer;
/// Exact offered transport destinations share preview and execution admission.
mod transport;
/// Exact adjacent source execution admission, not a route forecast.
pub(in crate::gameplay::runtime) mod offers;

/// Neighbor offsets used by original-style eight-direction land pathing.
const NEIGHBOR_DELTAS: [(i16, i16); 8] = [
    (1_i16, 1_i16),
    (1_i16, 0_i16),
    (0_i16, 1_i16),
    (-1_i16, 1_i16),
    (1_i16, -1_i16),
    (-1_i16, 0_i16),
    (0_i16, -1_i16),
    (-1_i16, -1_i16),
];

/// Input state for CTP2-style unit activation and click-drag movement.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct MovementInputState {
    /// Radar-origin pointer capture, independent of unit activation/path previews.
    pub(super) radar_drag: bool,
    /// Source switch ownership binds release to the same option and shown rectangle.
    pub(super) radar_switch:Option<(crate::gameplay::model::radar::RadarOption,crate::gameplay::ui_model::MenuRect)>,
    /// Held camera keys and source presentation clock, never movement authority.
    pub(super) camera_control: super::camera_input::CameraControl,
    /// Unit currently activated by the player for path planning.
    active_unit: Option<UnitId>,
    /// Explicit Attack-button target picking, never authority to execute combat.
    attack_targeting: bool,
    /// Drawable CTP2 path preview, matching `SelectedItem::SetDrawablePathDest`.
    preview: Option<MovementPathPreview>,
    /// In-progress click-drag state from `StartMoveClick`/`MoveDrag`.
    drag: Option<MovementDrag>,
    /// Last drawn source glyphs; stale receipts block map retargeting.
    presented: super::actor_hits::ActorHits,
    /// Presentation clocks and accepted paths; never used for command validation.
    pub(super) actors: super::animation::ActorAnimations,
}

/// Drawable legal and stop-feedback paths for one activated unit.
#[derive(Debug, Clone, PartialEq, Eq)]
struct MovementPathPreview {
    /// Unit whose path is being previewed.
    unit_id: UnitId,
    /// Tile where the path starts.
    origin: MapPoint,
    /// Legal path segment equivalent to CTP2 `m_good_path`, excluding origin.
    good_path: Vec<MapPoint>,
    /// Invalid continuation equivalent to CTP2 `m_bad_path`, excluding origin.
    bad_path: Vec<MapPoint>,
    /// Explicit offered action, not a route estimate or traversal permission.
    offer:Option<&'static str>,
}

/// In-progress click-drag state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct MovementDrag {
    /// Unit being ordered by this drag.
    unit_id: UnitId,
    /// Tile where the drag started.
    origin: MapPoint,
    /// Exact authoritative revision at gesture start; later receipts cannot rebase it.
    revision: Option<i64>,
    /// Tile under the pointer at gesture start; may differ from canonical origin.
    gesture_origin: MapPoint,
    /// Whether the cursor has left the gesture tile, matching `m_isDragging`.
    has_left_origin: bool,
    /// Exact city to cycle to on a stationary repeated click, never after a drag.
    cycle_city: Option<crate::gameplay::model::CityId>,
}

/// One pathfinding neighbor candidate with deterministic tie-breaking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct NeighborCandidate {
    /// Neighbor tile.
    point: MapPoint,
    /// Chebyshev distance from neighbor to target.
    distance: u16,
    /// Stable source-order ordinal for equal-distance candidates.
    ordinal: u8,
}

impl MovementInputState {
    /// Exact offered selected/all landing feedback, shared with map dispatch.
    pub(super) fn preview_landing_to(&mut self,state:&GameState,ui:&crate::gameplay::ui_model::InGameUiModel,point:MapPoint) {transport::preview(self,state,ui,point);}
    /// Explicit offered action rather than an estimated route/turn count.
    pub(super) fn offered_label(&self)->Option<&'static str> {self.preview.as_ref().and_then(|preview|preview.offer)}
    /// Records actually drawn source descriptors, without applying gameplay facts.
    pub(super) fn record_presented(
        &mut self,
        state: &GameState,
        targets: Vec<super::actor_hits::ActorHit>,
    ) {
        self.presented.replace(state, targets);
    }
    /// Current exact owned body under the pointer, using cached alpha rather than grid.
    pub(super) fn presented_unit_at(&self, state: &GameState, x: i32, y: i32) -> Option<UnitId> {
        self.presented.at(state, x, y)
    }
    /// Held movement gestures remain movement, even over an otherwise selectable body.
    pub(super) const fn has_drag(&self) -> bool {
        self.drag.is_some()
    }
    /// Root source-geometry equality may renew only fresh picking, never held intentions.
    pub(super) fn retain_equivalent_presentation(&mut self,state:&GameState)->bool {self.presented.retain_equivalent(state)}
    /// A changed authoritative frame must not lend stale movement/context feedback.
    pub(super) fn presentation_stale(&self, state: &GameState) -> bool {
        self.presented.stale(state)
    }
    /// Returns the currently active unit.
    #[must_use]
    pub(super) const fn active_unit(&self) -> Option<UnitId> {
        self.active_unit
    }

    /* Released ctp2_source/ctp2_code/ui/interface/controlpanelwindow.cpp::
     * BeginOrderDelivery enters CP_TARGETING_MODE_ORDER_PENDING for
     * default/gamedata/Orders.txt::ORDER_ATTACK. Keep target choice distinct
     * from ordinary movement. UnitTab's existing slot1/upsi27 control/art and
     * all scaling stay unchanged; only a later exact server quote can execute.
     */
    /// Arms source-style Attack target selection after activating an exact unit.
    pub(super) fn target_attack(&mut self) {
        self.attack_targeting = self.active_unit.is_some();
        self.preview = None;
    }

    /// Whether empty-cell movement must be suppressed while choosing an attack.
    pub(super) const fn attack_targeting(&self) -> bool { self.attack_targeting }

    /// Cancels pending target selection without changing the selected model unit.
    pub(super) fn cancel_attack_targeting(&mut self) {
        self.attack_targeting = false;
        self.cancel_drag();
    }

    /// Returns the current legal path preview.
    #[must_use]
    pub(super) fn planned_path(&self) -> &[MapPoint] {
        self.preview
            .as_ref()
            .map_or(&[], |preview| preview.good_path.as_slice())
    }

    /// Returns the current invalid stop-feedback path preview.
    #[must_use]
    pub(super) fn planned_bad_path(&self) -> &[MapPoint] {
        self.preview
            .as_ref()
            .map_or(&[], |preview| preview.bad_path.as_slice())
    }

    /// Returns the origin tile for the current path preview.
    #[must_use]
    pub(super) fn planned_path_origin(&self) -> Option<MapPoint> {
        self.preview.as_ref().map(|preview| preview.origin)
    }

    /// Returns the origin tile for the current invalid stop-feedback path.
    #[must_use]
    pub(super) fn planned_bad_path_origin(&self) -> Option<MapPoint> {
        let preview = self.preview.as_ref()?;
        preview.good_path.last().copied().or(Some(preview.origin))
    }

    /// Starts a potential drag for the active unit.
    fn begin_drag(&mut self, state: &GameState, unit_id: UnitId, origin: MapPoint) {
        self.active_unit = Some(unit_id);
        self.attack_targeting = false;
        self.preview = Some(MovementPathPreview {
            unit_id,
            origin,
            good_path: Vec::new(),
            bad_path: Vec::new(),
            offer:None,
        });
        self.drag = Some(MovementDrag {
            unit_id,
            origin,
            revision: state.viewer.as_ref().map(|viewer| viewer.revision),
            gesture_origin: origin,
            has_left_origin: false,
            cycle_city: None,
        });
    }

    /// Recomputes the hover path without creating a submittable drag order.
    pub(super) fn preview_path_to(&mut self, state: &GameState, target: MapPoint) {
        if self.attack_targeting {
            self.retain_selectable(state);
            return;
        }
        self.update_path_to(state, target, false);
    }

    /// Recomputes the current drag path to a visible map point.
    pub(super) fn extend_drag_to(&mut self, state: &GameState, target: MapPoint) {
        if self.attack_targeting {
            self.retain_selectable(state);
            return;
        }
        self.update_path_to(state, target, true);
    }

    /// Completes a CTP2 pathing click on a hovered destination.
    pub(super) fn finish_preview_order_to(
        &mut self,
        state: &GameState,
        target: MapPoint,
    ) -> Option<(UnitId, Vec<MapPoint>)> {
        let active_unit_id = self.active_unit?;
        self.update_path_to(state, target, false);
        self.drag = None;
        let preview = self.preview.take()?;
        self.active_unit = Some(preview.unit_id);
        if preview.unit_id != active_unit_id || preview.good_path.is_empty() {
            return None;
        }
        Some((preview.unit_id, preview.good_path))
    }

    /// Exact live gesture actor; combat does not need an unoccupied movement path.
    pub(super) fn attack_drag_unit(&self) -> Option<UnitId> {
        self.drag.filter(|drag| drag.has_left_origin).map(|drag| drag.unit_id)
    }

    /// Returns a captured city only on a current stationary repeated release.
    pub(super) fn finish_city_click(&self, state: &GameState) -> Option<crate::gameplay::model::CityId> {
        let drag = self.drag?;
        let id = drag.cycle_city?;
        (!drag.has_left_origin && drag.revision == state.viewer.as_ref().map(|viewer| viewer.revision)
            && state.selected_unit == Some(drag.unit_id)
            && super::super::model::selection::selectable_city(state,id).is_some_and(|city| city.position == drag.origin)).then_some(id)
    }

    /// Completes the drag; accepted displacement later clears unit activation.
    pub(super) fn finish_drag(&mut self) -> Option<(UnitId, Vec<MapPoint>)> {
        let drag = self.drag.take()?;
        self.active_unit = Some(drag.unit_id);
        if !drag.has_left_origin {
            return None;
        }
        let preview = self.preview.take()?;
        if preview.unit_id != drag.unit_id
            || preview.origin != drag.origin
            || preview.good_path.is_empty()
        {
            return None;
        }
        Some((drag.unit_id, preview.good_path))
    }

    /// Cancels in-progress pathing without clearing unit activation.
    pub(super) fn cancel_drag(&mut self) {
        self.drag = None;
        self.preview = None;
    }

    /// Clears selection-specific input while preserving animation/profile clocks.
    pub(super) fn deactivate(&mut self) {
        self.attack_targeting = false;
        self.active_unit = None;
        self.cancel_drag();
    }

    /// Clears activation if the unit no longer exists as a selectable human unit.
    pub(super) fn retain_selectable(&mut self, state: &GameState) {
        if self.drag.is_some_and(|drag| {
            drag.revision != state.viewer.as_ref().map(|viewer| viewer.revision)
                || !state.units.iter().any(|unit| {
                    unit.id == drag.unit_id
                        && unit.alive
                        && unit.owner == PlayerId::Human
                        && unit.position == drag.origin
                })
        }) {
            self.cancel_drag();
        }
        /* Released ui/aui_ctp2/SelItem.cpp::Deselect clears drawable paths and
         * pathing state. Handoff must retire the old active reticle/path as well.
         */
        if self.active_unit.is_some_and(|unit_id| {
            state.selected_unit != Some(unit_id) || !state
                .units
                .iter()
                .any(|unit| unit.id == unit_id && unit.alive && unit.owner == PlayerId::Human)
        }) {
            self.attack_targeting = false;
            self.active_unit = None;
            self.drag = None;
            self.preview = None;
        }
    }

    /// Recomputes drawable pathing from the active unit to a cursor tile.
    fn update_path_to(&mut self, state: &GameState, target: MapPoint, mark_dragging: bool) {
        self.retain_selectable(state);
        let Some(active_unit_id) = self.active_unit else {
            return;
        };
        let Some(unit) = state
            .units
            .iter()
            .find(|unit| unit.id == active_unit_id && unit.alive && unit.owner == PlayerId::Human)
        else {
            self.active_unit = None;
            self.drag = None;
            self.preview = None;
            return;
        };
        let origin = self
            .drag
            .filter(|drag| drag.unit_id == active_unit_id)
            .map_or(unit.position, |drag| drag.origin);
        if mark_dragging {
            if let Some(drag) = self.drag.as_mut() {
                if drag.unit_id == active_unit_id {
                    if !drag.has_left_origin && target == drag.gesture_origin {
                        return;
                    }
                    if target != drag.gesture_origin {
                        drag.has_left_origin = true;
                    }
                }
            }
        }
        /* Released ArmyData.cpp::FinishMove/MoveIntoTransport treats the
         * adjacent carrier cell as boarding, not a land movement tile. The
         * shared exact offer in ui_model/transport/boarding.rs also owns native
         * click/drag dispatch. Draw its one-cell valid target segment instead
         * of a red impossible-water continuation; never submit it as move.
         * Existing source path markers/reticles/scaling remain unchanged.
         */
        self.preview = Some(if target!=origin && !crate::gameplay::ui_model::transport::boarding::actions(state,active_unit_id,Some(target)).is_empty() {
            MovementPathPreview {unit_id:active_unit_id,origin,good_path:vec![target],bad_path:Vec::new(),offer:Some("Board Transport")}
        } else {path_preview_between(state, active_unit_id, origin, target)});
    }
}

/// Uses the actual opaque glyph ID, consuming stale-frame clicks safely.
pub(super) fn begin_presented_unit_drag(
    state: &mut GameState,
    movement: &mut MovementInputState,
    camera: &super::Camera,
    x: i32,
    y: i32,
) -> bool {
    pointer::begin_presented(state, movement, camera, x, y)
}
/// Resting map-cell interaction excludes traveling actors at phantom destinations.
pub(super) fn begin_map_unit_drag(
    state: &mut GameState,
    movement: &mut MovementInputState,
    point: MapPoint,
) -> bool {
    pointer::begin_map(state, movement, point)
}

/// Activates an owned unit and starts the same potential drag, matching CTP2 `SelectArmyStartMoveClick`.
pub(super) fn begin_or_activate_unit_drag(
    state: &mut GameState,
    movement: &mut MovementInputState,
    point: MapPoint,
) -> bool {
    if let Some(selected) = state
        .selected_unit()
        .filter(|unit| unit.owner == PlayerId::Human && unit.position == point)
        .map(|unit| unit.id)
    {
        movement.begin_drag(state, selected, point);
        return true;
    }
    if let Some(active_id) = movement.active_unit() {
        if state.units.iter().any(|unit| {
            unit.id == active_id
                && unit.alive
                && unit.owner == PlayerId::Human
                && unit.position == point
        }) {
            movement.begin_drag(state, active_id, point);
            return true;
        }
    }
    if let Some(unit_id) = human_unit_at(state, point) {
        if state.select_unit(unit_id) {
            movement.begin_drag(state, unit_id, point);
            return true;
        }
    }
    false
}

/// Returns the topmost human unit on a map tile.
fn human_unit_at(state: &GameState, point: MapPoint) -> Option<UnitId> {
    state
        .units
        .iter()
        .find(|unit| unit.alive && unit.owner == PlayerId::Human && unit.position == point)
        .map(|unit| unit.id)
}

/// Builds a legal/invalid path preview between two map points.
fn path_preview_between(
    state: &GameState,
    unit_id: UnitId,
    origin: MapPoint,
    target: MapPoint,
) -> MovementPathPreview {
    if target == origin {
        return MovementPathPreview {
            unit_id,
            origin,
            good_path: Vec::new(),
            bad_path: Vec::new(),
            offer:None,
        };
    }
    if offers::current_move(state,unit_id,target) {return MovementPathPreview {unit_id,origin,good_path:vec![target],bad_path:Vec::new(),offer:None};}
    if !crate::gameplay::ui_model::transport::landing_cell(state,target) && is_passable(state, unit_id, target) {
        if let Some(good_path) = computed_path_between(state, unit_id, origin, target) {
            return MovementPathPreview {
                unit_id,
                origin,
                good_path,
                bad_path: Vec::new(),
                offer:None,
            };
        }
    }
    MovementPathPreview {
        unit_id,
        origin,
        good_path: Vec::new(),
        bad_path: super::journeys::world_line(state, origin, target),
        offer:None,
    }
}

/// Builds an eight-direction passability-aware path between two tiles, excluding the start tile.
fn computed_path_between(
    state: &GameState,
    unit_id: UnitId,
    start: MapPoint,
    target: MapPoint,
) -> Option<Vec<MapPoint>> {
    if state
        .viewer
        .as_ref()
        .is_some_and(|viewer| viewer.interface.supports("retained_movement_orders"))
        && state.in_bounds(target)
    {
        return Some(super::journeys::world_line(state, start, target));
    }
    if start == target {
        return Some(Vec::new());
    }
    if !state.in_bounds(start) || !is_passable(state, unit_id, target) {
        return None;
    }
    let count = usize::from(state.width).checked_mul(usize::from(state.height))?;
    let mut costs = vec![u32::MAX; count];
    let mut parents = vec![None; count];
    costs[tile_index(start, state.width, state.height)?] = 0;
    let mut queue = BinaryHeap::new();
    queue.push(Reverse((0_u32, start.tile_distance(target), start)));
    while let Some(Reverse((cost, _, current))) = queue.pop() {
        if cost != costs[tile_index(current, state.width, state.height)?] {
            continue;
        }
        if current == target {
            return reconstruct_path(start, target, &parents, state.width, state.height);
        }
        for neighbor in ordered_neighbors(state, current, target) {
            if !is_passable(state, unit_id, neighbor) {
                continue;
            }
            let next = cost.saturating_add(
                crate::gameplay::model::planning::cost(state, neighbor).unwrap_or(1),
            );
            let index = tile_index(neighbor, state.width, state.height)?;
            if next < costs[index] {
                costs[index] = next;
                parents[index] = Some(current);
                queue.push(Reverse((next, neighbor.tile_distance(target), neighbor)));
            }
        }
    }
    None
}

/// Reconstructs a path from parent links, excluding the start tile.
fn reconstruct_path(
    start: MapPoint,
    target: MapPoint,
    parents: &[Option<MapPoint>],
    width: u16,
    height: u16,
) -> Option<Vec<MapPoint>> {
    let mut reversed = Vec::new();
    let mut current = target;
    while current != start {
        reversed.push(current);
        let index = tile_index(current, width, height)?;
        current = parents.get(index).copied().flatten()?;
    }
    reversed.reverse();
    Some(reversed)
}

/// Returns passable eight-direction neighbors in deterministic CTP2-like target-biased order.
fn ordered_neighbors(
    state: &GameState,
    current: MapPoint,
    target: MapPoint,
) -> Vec<MapPoint> {
    let mut candidates = Vec::with_capacity(NEIGHBOR_DELTAS.len());
    for (ordinal, (dx, dy)) in NEIGHBOR_DELTAS.iter().copied().enumerate() {
        let Some(topology) = crate::gameplay::model::topology::Topology::from_state(state) else { continue; };
        let Some(point) = topology.offset(current, dx, dy).filter(|point| *point != current) else {
            continue;
        };
        candidates.push(NeighborCandidate {
            point,
            distance: topology.distance(point, target),
            ordinal: u8::try_from(ordinal).map_or(u8::MAX, |value| value),
        });
    }
    candidates.sort_by(|left, right| {
        left.distance
            .cmp(&right.distance)
            .then(left.ordinal.cmp(&right.ordinal))
    });
    candidates
        .into_iter()
        .map(|candidate| candidate.point)
        .collect()
}

/// Returns whether a land unit may enter a point.
fn is_passable(state: &GameState, unit_id: UnitId, point: MapPoint) -> bool {
    let Some(tile) = state.tile(point) else {
        return false;
    };
    let unit = state.viewer.as_ref().and_then(|viewer| {
        viewer
            .units
            .iter()
            .find(|unit| UnitId::from_server_id(&unit.id) == unit_id)
    });
    let domain = unit
        .and_then(|unit| unit.facts["domain"].as_str())
        .unwrap_or("land");
    if tile.fog == crate::gameplay::model::FogState::Hidden {
        return true;
    }
    if let Some(planning) = state
        .viewer
        .as_ref()
        .and_then(|viewer| {
            viewer
                .tiles
                .iter()
                .find(|source| source.x == point.x && source.y == point.y)
        })
        .and_then(|source| source.planning.as_ref())
    {
        return planning.accessible
            && planning.cost > 0
            && planning.domains.iter().any(|allowed| allowed == domain);
    }
    match domain {
        "sea" => !tile.terrain.passable_by_land(),
        "air" | "space" | "amphibious" => true,
        _ => tile.terrain.passable_by_land(),
    }
}

/// Returns a row-major tile index for a map point.
fn tile_index(point: MapPoint, width: u16, height: u16) -> Option<usize> {
    if point.x >= width || point.y >= height {
        return None;
    }
    usize::from(point.y)
        .checked_mul(usize::from(width))
        .and_then(|row| row.checked_add(usize::from(point.x)))
}

#[cfg(test)]
mod tests {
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
}

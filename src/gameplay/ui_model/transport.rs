//! Own source transport inspection and immutable selected/all-cargo unloading.
use super::{InGameUiModel, management::ManagerWidget};
use crate::gameplay::{
    model::{GameState, MapPoint, UnitId},
    server::{ServerUnitProjection, interface::LegalAction},
};
use alloc::collections::BTreeSet;

/// Source controlpanel capacity, not an invented expandable/scaled cargo grid.
const SLOTS: usize = 5_usize;
/// Source lower-panel styles and runtime cargo/tick artwork.
mod panel;
/// Exact same-tile/adjacent whole-army boarding offers shared by buttons and map.
pub(in crate::gameplay) mod boarding;
/// Immutable map target capture and current received-action matching.
mod targeting;
/// Explicit multi-cargo intents, serialized with fresh unsent authorization only.
pub mod transfers;

/* Released ctp2_source/ctp2_code/ui/interface/UnitControlPanel.cpp::
 * {constructor,SetSelectionMode,UpdateSingleSelectionDisplay,
 * UpdateTransportSelectionDisplay,DrawCargoCallback,TransportImageCallback,
 * GetSelectedCargo,UnsetCargoButtons} owns the carrier and five local switches.
 * UnitControlPanel::GiveOrder -> controlpanelwindow.cpp::{BeginOrderDelivery,OrderDeliveryUpdate}
 * and default/gamedata/Orders.txt::{ORDER_BOARD_TRANSPORT,ORDER_UNLOAD} bind
 * passenger Board slot9 and selected-carrier Unload slot10/map destination.
 * Installed ctp2/ctp2_data/english/uidata/layouts/controlpanel.ldl::UnitTab.
 * TabPanel.UnitSelectionDisplay.{SingleSelect,TransportSelect} supplies styles;
 * panel.rs cites derived picture/tick/slot geometry beside those decisions.
 *
 * Server visibility.go::{embarkActions,disembarkActions} publishes literal
 * passenger/carrier or passenger/tile payloads. Cargo has EMPTY tile_id and is
 * correctly absent from map actors; read only the own viewer, never fabricate a
 * cargo actor/position. Ordinary HTTP disembark is single-unit: transfers.rs
 * captures explicit selected/all cargo and one target, then runtime delivers
 * freshly authorized UNSENT exact bodies only after OWN receipts. No fake atomic
 * payload, rejected-command replay or optimistic cargo membership. Versioned
 * whole-army/adjacent boarding now uses exact server offers via boarding.rs;
 * never move land units onto water or mint membership locally. No calls here.
 */
/// Presentation-only actions shared by semantic and native source controls.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Original carrier portrait opens the five cargo switches, no order.
    Inspect,
    /// Toggle an exact current owned carried-unit identity.
    Toggle(String),
}
/// Local panel state; canonical transport/movement facts remain in the projection.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct State {
    /// Carrier whose source cargo body is open.
    carrier: Option<String>,
    /// Original independently selected cargo switches.
    selected: BTreeSet<String>,
    /// Exact offered commands captured once at target-mode entry.
    target: Option<targeting::Target>,
}
impl State {
    /// Whether the next map destination belongs to an explicit Unload order.
    #[must_use]
    pub const fn targeting(&self) -> bool {
        self.target.is_some()
    }
    /// Cancel only the pending order, never an approved command or cargo facts.
    pub fn cancel_target(&mut self) {
        self.target = None;
    }
    /// Source `SelectedUnit` returns to single selection; no canonical mutation.
    pub fn close(&mut self) {
        *self = Self::default();
    }
}
/// Current selected transport is a real living own map actor, not cargo or a guess.
pub(in crate::gameplay) fn carrier(state: &GameState) -> Option<&ServerUnitProjection> {
    let selected = state.selected_unit()?;
    let viewer = state.viewer.as_ref()?;
    let mut matches = viewer
        .units
        .iter()
        .filter(|source| UnitId::from_server_id(&source.id) == selected.id);
    let source = matches.next()?;
    if matches.next().is_some()
        || owned(state, &source.id).is_none()
        || source.tile_id.is_empty()
        || !clear_transport(source)
        || !clear_flag(source, "in_space")
        || source.facts["cargo_capacity"]
            .as_u64()
            .is_none_or(|capacity| capacity == 0_u64)
    {
        return None;
    }
    Some(source)
}
/// Exact current own cargo, in received display order (not a canonical manifest claim).
pub(in crate::gameplay) fn cargo<'state>(
    state: &'state GameState,
    carrier_id: &str,
) -> Vec<&'state ServerUnitProjection> {
    manifest(state, carrier_id).unwrap_or_default()
}
/// A malformed/foreign/duplicate child is unknown, never a partial known count.
fn manifest<'state>(
    state: &'state GameState,
    carrier_id: &str,
) -> Option<Vec<&'state ServerUnitProjection>> {
    owned(state, carrier_id)?;
    let viewer = state.viewer.as_ref()?;
    let mut result = Vec::new();
    for unit in &viewer.units {
        if unit.facts["transport_id"].as_str() == Some(carrier_id) {
            owned(state, &unit.id)?;
            if !unit.tile_id.is_empty() {
                return None;
            }
            result.push(unit);
        } else if unit.tile_id.is_empty()
            && state.roster.viewer() == Some(unit.owner_id.as_str())
            && unit
                .facts
                .get("transport_id")
                .is_some_and(|value| value.as_str().is_none())
        {
            return None;
        }
    }
    Some(result)
}
/// Explicit viewer identity and unique raw ID prevent foreign/duplicate aliases.
fn owned<'state>(state: &'state GameState, id: &str) -> Option<&'state ServerUnitProjection> {
    let owner = state.roster.viewer()?;
    let mut matches = state
        .viewer
        .as_ref()?
        .units
        .iter()
        .filter(|unit| unit.id == id && !id.is_empty());
    let unit = matches.next()?;
    (matches.next().is_none()
        && unit.owner_id == owner
        && clear_flag(unit, "stale")
        && clear_flag(unit, "in_space"))
    .then_some(unit)
}
/// Go omitempty false is known; malformed explicit status isn't an invented false.
fn clear_flag(unit: &ServerUnitProjection, key: &str) -> bool {
    unit.facts
        .get(key)
        .is_none_or(|value| value.as_bool() == Some(false))
}
/// A carrier cannot itself be loaded inside another carrier.
fn clear_transport(unit: &ServerUnitProjection) -> bool {
    unit.facts
        .get("transport_id")
        .is_none_or(|value| value.as_str() == Some(""))
}
/// Local controls can inspect/toggle while Pending without sending any command.
pub(in crate::gameplay) fn apply(
    state: &GameState,
    ui: &mut InGameUiModel,
    action: Action,
) -> bool {
    let Some(transport) = carrier(state) else {
        return false;
    };
    let carried = cargo(state, &transport.id);
    ui.management.transport_transfers.cancel();
    let local = &mut ui.management.transport;
    match action {
        Action::Inspect => {
            if carried.is_empty() {
                return false;
            }
            local.carrier = Some(transport.id.clone());
            local.selected.clear();
            local.cancel_target();
            ui.stack_expanded = false;
        }
        Action::Toggle(id) => {
            if local.carrier.as_deref() != Some(transport.id.as_str())
                || !carried.iter().take(SLOTS).any(|unit| unit.id == id)
            {
                return false;
            }
            if !local.selected.remove(&id) {
                local.selected.insert(id);
            }
            local.cancel_target();
        }
    }
    true
}
/// Only an exact still-selected carrier can own the original transport body.
pub(in crate::gameplay) fn visible(state: &GameState, ui: &InGameUiModel) -> bool {
    !ui.stack_expanded
        && carrier(state).is_some_and(|carrier| {
            ui.management.transport.carrier.as_deref() == Some(carrier.id.as_str())
                && !cargo(state, &carrier.id).is_empty()
        })
}
/// Current exposed source widgets also own semantic activation; no painted-only UI.
pub(in crate::gameplay) fn widgets(state: &GameState, ui: &InGameUiModel) -> Vec<ManagerWidget> {
    panel::widgets(state, ui)
}
/// Source `CanTransport` may open cargo inspection even without a legal destination.
pub(in crate::gameplay) fn can_unload(state: &GameState) -> bool {
    carrier(state).is_some_and(|transport| !cargo(state, &transport.id).is_empty())
}
/// Captures only current own cargo payloads offered for this selected carrier.
pub(in crate::gameplay) fn unload_actions(state: &GameState) -> Vec<&LegalAction> {
    let Some(transport) = carrier(state) else {
        return Vec::new();
    };
    let Some(viewer) = state.viewer.as_ref() else {
        return Vec::new();
    };
    let carried = cargo(state, &transport.id);
    viewer
        .interface
        .legal_actions
        .iter()
        .filter(|action| {
            action.route == "disembark"
                && action.http_supported()
                && crate::gameplay::server::commands::shape(
                    &action.payload,
                    &["unit_id", "tile_id"],
                    &[],
                )
                && action.payload["unit_id"].as_str() == Some(action.entity_id.as_str())
                && action.payload["tile_id"].as_str() == Some(action.target_id.as_str())
                && carried.iter().any(|unit| unit.id == action.entity_id)
                && viewer
                    .tiles
                    .iter()
                    .any(|tile| tile.id == action.target_id && !tile.stale)
        })
        .collect()
}
/// Open source cargo inspection or enter exact map targeting, never pick a first cargo.
pub(in crate::gameplay) fn begin_unload(state: &GameState, ui: &mut InGameUiModel) -> bool {
    targeting::begin(state, ui)
}
/// Resolve a map cell against captured/current public offers without changing facts.
#[cfg(test)]
pub(in crate::gameplay) fn choose(
    state: &GameState,
    ui: &mut InGameUiModel,
    point: MapPoint,
) -> Option<super::management::ManagerCommand> {
    targeting::choose(state, ui, point)
}
/// Resolve every captured passenger at one exact map cell as one immutable intent.
pub(in crate::gameplay) fn choose_plan(
    state: &GameState,
    ui: &mut InGameUiModel,
    point: MapPoint,
) -> Option<transfers::Plan> {
    targeting::choose_plan(state, ui, point)
}
/// Exact current shore gesture shares all-cargo/selected-cargo target admission.
pub(in crate::gameplay) fn landing_plan(state:&GameState,ui:&InGameUiModel,point:MapPoint)->Option<transfers::Plan> {targeting::plan_at(state,ui,point)}

/* Released ArmyData::ExecuteUnloadOrder/FinishUnloadOrder handles adjacent
 * landing; FinishMove retains carrier entry to cities. Here a known land cell
 * only DISAMBIGUATES a shore gesture: stale/unknown cargo cannot authorize
 * unloading or silently fall through to an illegal retained carrier move.
 * Only landing_plan's exact fresh offers authorize dispatch. Preserve explicit
 * current ship-move offers and city exceptions rather than imposing new rules.
 */
/// Known adjacent land is a transport landing destination, never ordinary sailing.
/// Cities retain authoritative carrier-entry exceptions; offers can still unload there.
pub(in crate::gameplay) fn landing_cell(state:&GameState,point:MapPoint)->bool {
    let Some(transport)=carrier(state).filter(|transport|transport.facts["domain"].as_str()==Some("sea")) else {return false;};
    let Some(origin)=state.selected_unit().map(|unit|unit.position) else {return false;};
    let Some(viewer)=state.viewer.as_ref() else {return false;};
    let mut targets=viewer.tiles.iter().filter(|tile|(tile.x,tile.y)==(point.x,point.y));
    let Some(target)=targets.next() else {return false;};
    if target.id==transport.tile_id {return false;}
    if viewer.interface.legal_actions.iter().any(|action|action.route=="move"&&action.entity_id==transport.id&&action.target_id==target.id&&action.payload["unit_id"].as_str()==Some(transport.id.as_str())&&action.payload["tile_id"].as_str()==Some(target.id.as_str())) {return false;}
    targets.next().is_none()
        && point!=origin && crate::gameplay::model::topology::Topology::from_state(state).is_some_and(|topology|topology.distance(origin,point)<=1_u16)
        && state.tile(point).is_some_and(|tile|tile.terrain.passable_by_land()&&tile.fog!=crate::gameplay::model::FogState::Hidden)
        && !viewer.cities.iter().any(|city|city.tile_id==target.id)
}

/// Cursor eligibility is based on the same exact current target, not local simulation.
pub(in crate::gameplay) fn accepts(state: &GameState, ui: &InGameUiModel, point: MapPoint) -> bool {
    targeting::accepts(state, ui, point)
}
/// Receipt/selection changes retire stale captures and vanished local switch IDs.
pub(in crate::gameplay) fn reconcile(state: &GameState, ui: &mut InGameUiModel) {
    let Some(transport) = carrier(state) else {
        ui.management.transport.close();
        return;
    };
    let local = &mut ui.management.transport;
    if local.carrier.as_ref().is_some_and(|id| id != &transport.id) {
        local.close();
        return;
    }
    let carried = cargo(state, &transport.id);
    if carried.is_empty() {
        local.close();
        return;
    }
    local
        .selected
        .retain(|id| carried.iter().take(SLOTS).any(|unit| unit.id == *id));
    if local
        .target
        .as_ref()
        .is_some_and(|target| !targeting::current(state, target))
    {
        local.cancel_target();
    }
}

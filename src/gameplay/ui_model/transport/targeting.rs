//! Immutable current-carrier/cargo/revision map target; no route or world simulation.
use super::{InGameUiModel, ManagerCommand, MapPoint, cargo, carrier, unload_actions};
use crate::gameplay::{
    model::{GameState, NetworkStatus},
    server::{ServerTileProjection, ServerUnitProjection},
};

/* Released controlpanelwindow.cpp::{BeginOrderDelivery,OrderDeliveryUpdate} and
 * ArmyData.cpp::{ExecuteUnloadOrder,FinishUnloadOrder} deliver ORDER_UNLOAD to a selected
 * adjacent map position, not a generated target popup or a first cargo guess.
 * Orders.txt::ORDER_UNLOAD (AdjacentPosition/CanTransport,Range1,slot10) supplies
 * that interaction; controlpanel.ldl::TransportSelect.Cargo0..4 supplies explicit
 * cargo switches. Server333ca878 HTTP disembark takes ONE unit_id/tile_id only.
 * This integration supports that exact single-cargo offer, opening original cargo
 * inspection when the user must select one; no fake atomic all-cargo command.
 */
/// Complete immutable source-target authorization captured at one user action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Target {
    /// Revision displayed when the order was requested.
    revision: i64,
    /// Exact selected transport, never a cargo map position.
    carrier: ServerUnitProjection,
    /// Exact selected passenger facts, not only an ID/revision that could rebind.
    passenger: ServerUnitProjection,
    /// Exact supplied current action payloads, never reconstructed movement.
    choices: Vec<ManagerCommand>,
}
/// Opening inspection/targeting never sends a command or changes carried units.
pub(super) fn begin(state: &GameState, ui: &mut InGameUiModel) -> bool {
    if state.network != NetworkStatus::Ready {
        return false;
    }
    let Some(transport) = carrier(state) else {
        return false;
    };
    let carried = cargo(state, &transport.id);
    if carried.is_empty() {
        return false;
    }
    let local = &mut ui.management.transport;
    if local.carrier.as_deref() != Some(transport.id.as_str()) {
        local.carrier = Some(transport.id.clone());
        local.selected.clear();
    }
    local.cancel_target();
    ui.stack_expanded = false;
    local
        .selected
        .retain(|id| carried.iter().any(|unit| unit.id == *id));
    if local.selected.is_empty() && carried.len() == 1_usize {
        local.selected.insert(carried[0_usize].id.clone());
    }
    if local.selected.len() != 1_usize {
        "Select exactly one carried unit to unload; the server has no atomic multi-cargo offer"
            .clone_into(&mut ui.status_text);
        return true;
    }
    let Some(passenger) = local.selected.iter().next().cloned() else {
        return false;
    };
    let mut choices = Vec::new();
    for action in unload_actions(state)
        .into_iter()
        .filter(|action| action.entity_id == passenger)
    {
        if let Some(command) = ManagerCommand::advertised(state, action) {
            if !choices.contains(&command) {
                choices.push(command);
            }
        }
    }
    if choices.is_empty() {
        "No current unload destination is offered for this cargo".clone_into(&mut ui.status_text);
        return true;
    }
    let Some(viewer) = state.viewer.as_ref() else {
        return false;
    };
    let Some(passenger_record) = carried
        .into_iter()
        .find(|unit| unit.id == passenger)
        .cloned()
    else {
        return false;
    };
    local.target = Some(Target {
        revision: viewer.revision,
        carrier: transport.clone(),
        passenger: passenger_record,
        choices,
    });
    "Choose a map destination for the selected cargo".clone_into(&mut ui.status_text);
    true
}
/// Any real context/phase/receipt change retires the capture; no silent rebasing.
pub(super) fn current(state: &GameState, target: &Target) -> bool {
    let actions = unload_actions(state);
    state.network == NetworkStatus::Ready
        && state
            .viewer
            .as_ref()
            .is_some_and(|viewer| viewer.revision == target.revision)
        && carrier(state).is_some_and(|transport| transport == &target.carrier)
        && cargo(state, &target.carrier.id)
            .iter()
            .any(|unit| *unit == &target.passenger)
        && !target.choices.is_empty()
        && target.choices.iter().all(|command| {
            command.valid_for(state)
                && actions
                    .iter()
                    .any(|action| action.payload == command.payload)
        })
}
/// Map/cursor lookup uses unique received fresh tiles only; no hidden geometry.
fn tile<'state>(
    state: &'state GameState,
    command: &ManagerCommand,
) -> Option<&'state ServerTileProjection> {
    let id = command.payload["tile_id"].as_str()?;
    let mut tiles = state
        .viewer
        .as_ref()?
        .tiles
        .iter()
        .filter(|tile| tile.id == id);
    let first = tiles.next()?;
    (tiles.next().is_none() && !first.stale).then_some(first)
}
/// Duplicate aliases or conflicting same-cell bodies are not a first-choice shortcut.
fn at<'capture>(
    state: &GameState,
    target: &'capture Target,
    point: MapPoint,
) -> Option<&'capture ManagerCommand> {
    let mut candidates = target.choices.iter().filter(|command| {
        tile(state, command).is_some_and(|tile| tile.x == point.x && tile.y == point.y)
    });
    let command = candidates.next()?;
    (candidates.next().is_none()).then_some(command)
}
/// Native cursor feedback never grants execution independently of current capture.
pub(super) fn accepts(state: &GameState, ui: &InGameUiModel, point: MapPoint) -> bool {
    ui.management
        .transport
        .target
        .as_ref()
        .is_some_and(|target| current(state, target) && at(state, target, point).is_some())
}
/// One valid explicit map cell yields exactly one captured payload, then ends mode.
pub(super) fn choose(
    state: &GameState,
    ui: &mut InGameUiModel,
    point: MapPoint,
) -> Option<ManagerCommand> {
    let target = ui.management.transport.target.as_ref()?;
    if !current(state, target) {
        ui.management.transport.cancel_target();
        "The unload offer is no longer current".clone_into(&mut ui.status_text);
        return None;
    }
    let command = at(state, target, point).cloned();
    if command.is_some() {
        ui.management.transport.cancel_target();
    } else {
        "No current unload offer for that map cell".clone_into(&mut ui.status_text);
    }
    command
}

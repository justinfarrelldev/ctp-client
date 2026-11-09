//! Immutable current-carrier/selected-all-cargo/revision map target.
use super::{InGameUiModel, MapPoint, cargo, carrier, transfers::Plan, unload_actions};
use crate::gameplay::{
    model::{GameState, NetworkStatus},
    server::{ServerTileProjection, ServerUnitProjection},
    ui_model::management::ManagerCommand,
};

/* Released ctp2_source/ctp2_code/ui/interface/UnitControlPanel.cpp::
 * GetSelectedCargo and controlpanelwindow.cpp::OrderDeliveryClick mark selected
 * passengers; with no switches, ArmyData.cpp::ExecuteUnloadOrder unloads all.
 * FinishUnloadOrder then delivers ONE chosen map cell. Installed Orders.txt::
 * ORDER_UNLOAD(slot10/upsi03/AdjacentPosition/Range1) and controlpanel.ldl::
 * TransportSelect.Cargo0..4 keep current controls/cursors/dimensions/scaling.
 * Server HTTP disembark still takes one unit_id/tile_id: choose a complete
 * explicit selected/all intention, never silently a first passenger/target or
 * a fake atomic payload. transfers.rs serializes only current unsent offers.
 */
/// Complete immutable source-target authorization captured at one user action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Target {
    /// Revision displayed when the order was requested.
    revision: i64,
    /// Exact selected transport, never a cargo map position.
    carrier: ServerUnitProjection,
    /// Exact explicit selected passengers, or all source cargo with no switches.
    passengers: Vec<ServerUnitProjection>,
    /// Exact supplied current action payloads, never reconstructed movement.
    choices: Vec<ManagerCommand>,
}
/// Opening inspection/targeting sends no command and changes no carried unit.
pub(super) fn begin(state: &GameState, ui: &mut InGameUiModel) -> bool {
    if state.network != NetworkStatus::Ready {
        return false;
    }
    let Some(transport) = carrier(state) else {
        return false;
    };
    let carried = cargo(state, &transport.id);
    if carried.is_empty() || carried.len() > 5_usize {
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
    local.target=capture_target(state,transport,&local.selected);
    if local.target.is_none() {
        "No current unload destination is offered for every selected passenger".clone_into(&mut ui.status_text);
        return true;
    }
    "Choose one map destination for the selected cargo".clone_into(&mut ui.status_text);
    true
}
/// Shared exact target capture for U/button targeting and shore-directed gestures.
fn capture_target(state:&GameState,transport:&ServerUnitProjection,selected:&alloc::collections::BTreeSet<String>)->Option<Target> {
    if state.network!=NetworkStatus::Ready {return None;}
    let carried=cargo(state,&transport.id);
    if carried.is_empty()||carried.len()>5_usize||selected.iter().any(|id|!carried.iter().any(|unit|unit.id==*id)) {return None;}
    let passengers:Vec<_>=carried.into_iter().filter(|unit|selected.is_empty()||selected.contains(&unit.id)).cloned().collect();
    let mut choices=Vec::new();
    for action in unload_actions(state).into_iter().filter(|action|passengers.iter().any(|unit|unit.id==action.entity_id)) {
        if let Some(command)=ManagerCommand::advertised(state,action) {if !choices.contains(&command) {choices.push(command);}}
    }
    if choices.is_empty()||passengers.iter().any(|unit|!choices.iter().any(|command|command.payload["unit_id"].as_str()==Some(unit.id.as_str()))) {return None;}
    Some(Target {revision:state.viewer.as_ref()?.revision,carrier:transport.clone(),passengers,choices})
}

/* Released ArmyData.cpp::ExecuteUnloadOrder/FinishUnloadOrder and
 * UNIT_ORDER_MOVE_THEN_UNLOAD connect an adjacent shore gesture to selected/all
 * cargo, via UnitControlPanel::GetSelectedCargo and ControlPanelWindow::
 * OrderDeliveryClick (Orders.txt::ORDER_UNLOAD, controlpanel.ldl Order10).
 * This is ONLY a current exact offered adjacent landing. Reuse the same Plan
 * and treaty/receipt serialization as explicit U/Unload; never persist a local
 * sail-then-unload order across turns/reconnects or simulate a sea-unit land move.
 */
/// Pure feedback/execution admission; no local selection reset or cargo mutation.
pub(super) fn plan_at(state:&GameState,ui:&InGameUiModel,point:MapPoint)->Option<Plan> {
    let transport=carrier(state)?;
    let origin=state.selected_unit()?.position;
    if point==origin||crate::gameplay::model::topology::Topology::from_state(state)?.distance(origin,point)>1_u16 {return None;}
    let empty=alloc::collections::BTreeSet::new();
    let selected=if ui.management.transport.carrier.as_deref()==Some(transport.id.as_str()) {&ui.management.transport.selected}else{&empty};
    let target=capture_target(state,transport,selected)?;
    let commands=at(state,&target,point)?;
    Plan::capture(state,transport,target.passengers,commands)
}

/// Exact captured records, not a revision alone, establish current target context.
pub(super) fn current(state: &GameState, target: &Target) -> bool {
    let actions = unload_actions(state);
    let carried = cargo(state, &target.carrier.id);
    state.network == NetworkStatus::Ready
        && state
            .viewer
            .as_ref()
            .is_some_and(|viewer| viewer.revision == target.revision)
        && carrier(state).is_some_and(|transport| transport == &target.carrier)
        && target
            .passengers
            .iter()
            .all(|unit| carried.iter().any(|current| *current == unit))
        && !target.choices.is_empty()
        && target.choices.iter().all(|command| {
            command.valid_for(state)
                && actions
                    .iter()
                    .any(|action| action.payload == command.payload)
        })
}
/// Unique received fresh tile only, not hidden geometry or an ID alias.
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
/// All selected passengers need exactly one captured offer at the SAME map cell.
fn at(state: &GameState, target: &Target, point: MapPoint) -> Option<Vec<ManagerCommand>> {
    let mut commands = Vec::new();
    for passenger in &target.passengers {
        let mut matches = target.choices.iter().filter(|command| {
            command.payload["unit_id"].as_str() == Some(passenger.id.as_str())
                && tile(state, command).is_some_and(|tile| tile.x == point.x && tile.y == point.y)
        });
        let command = matches.next()?;
        if matches.next().is_some() {
            return None;
        }
        commands.push(command.clone());
    }
    (!commands.is_empty()).then_some(commands)
}
/// Native cursor feedback shares the complete explicit selected/all admission.
pub(super) fn accepts(state: &GameState, ui: &InGameUiModel, point: MapPoint) -> bool {
    ui.management
        .transport
        .target
        .as_ref()
        .is_some_and(|target| current(state, target) && at(state, target, point).is_some())
}
/// Captures one whole immutable user intention; no canonical mutation or dispatch.
pub(super) fn choose_plan(
    state: &GameState,
    ui: &mut InGameUiModel,
    point: MapPoint,
) -> Option<Plan> {
    let target = ui.management.transport.target.as_ref()?;
    if !current(state, target) {
        ui.management.transport.cancel_target();
        "The unload offer is no longer current".clone_into(&mut ui.status_text);
        return None;
    }
    let plan = at(state, target, point).and_then(|commands| {
        Plan::capture(state, &target.carrier, target.passengers.clone(), commands)
    });
    if plan.is_some() {
        ui.management.transport.cancel_target();
    } else {
        "No current common unload offer for that map cell".clone_into(&mut ui.status_text);
    }
    plan
}
/// Compatibility single-cargo caller cannot accidentally truncate a whole intent.
#[cfg(test)]
pub(super) fn choose(
    state: &GameState,
    ui: &mut InGameUiModel,
    point: MapPoint,
) -> Option<ManagerCommand> {
    let plan = choose_plan(state, ui, point)?;
    (plan.len() == 1_usize)
        .then(|| plan.first().cloned())
        .flatten()
}

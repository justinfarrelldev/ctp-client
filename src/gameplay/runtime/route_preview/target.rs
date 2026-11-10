//! Explicit manual/received-journey targets, not locally computed route geometry.
use crate::gameplay::{model::{GameState,MapPoint,PlayerId,UnitId},runtime::MovementInputState};

/// Exact active coordinate intent, otherwise the selected own received journey.
pub(in crate::gameplay::runtime) fn current(state:&GameState,input:&MovementInputState)->Option<(UnitId,MapPoint)> {
    if let Some(unit)=input.active_unit() {if let Some(target)=input.intent_target() {return Some((unit,target));}}
    let unit=state.selected_unit().filter(|unit|unit.alive&&unit.owner==PlayerId::Human)?;let viewer=state.viewer.as_ref()?;let player=state.roster.viewer()?;
    let mut orders=viewer.interface.movement_orders.iter().filter(|order|order.player_id==player&&(UnitId::from_server_id(&order.unit_id)==unit.id||order.unit_ids.iter().any(|id|UnitId::from_server_id(id)==unit.id)));
    let order=orders.next()?;if orders.next().is_some() {return None;}Some((unit.id,MapPoint::new(order.target_x,order.target_y)))
}
/// Only an actual advertised read schema can replace legacy destination feedback.
pub(in crate::gameplay::runtime) fn supported(state:&GameState)->bool {state.authoritative&&state.viewer.as_ref().is_some_and(|viewer|viewer.interface.supports("unit_route_preview"))}
/// Ordinary route forecasting never steals explicit boarding/unloading/assault gestures.
pub(in crate::gameplay::runtime) fn ordinary(state:&GameState,input:&MovementInputState,target:MapPoint)->bool {input.offered_label().is_none()&&!input.attack_targeting()&&!crate::gameplay::runtime::combat::foreign_at(state,target)&&!crate::gameplay::ui_model::transport::landing_cell(state,target)}

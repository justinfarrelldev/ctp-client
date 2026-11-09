//! Admit exact received boarding manifests without implementing transport mechanics.
use super::{owned,clear_transport,manifest};
use crate::gameplay::{model::{GameState,MapPoint,UnitId},server::interface::LegalAction};
use alloc::collections::BTreeSet;

/* Released ctp2_source/ctp2_code/gs/gameobj/ArmyData.cpp::FinishMove/
 * CanMoveIntoTransport/MoveIntoTransport (around5346,6070–6261) admits adjacent
 * boarding and the complete army, then UnitData.cpp::SetIsInTransport removes
 * army membership. UnitControlPanel::GiveOrder -> controlpanelwindow.cpp::
 * BeginOrderDelivery/OrderDeliveryClick uses Orders.txt::ORDER_BOARD_TRANSPORT
 * (slot9), and the ordinary map move also reaches FinishMove. Keep those paths
 * on the SAME exact server visibility.go::embarkActions offer; no intermediate
 * land-over-water move or local group split. Server engine/boarding.go owns
 * compatibility/movement/capacity matching atomically. Validate only exposed
 * ownership/manifest freshness here; never infer hidden cargo or assignments.
 * Current controlpanel.ldl Order9/civ3.ldl Move cursor geometry/scale unchanged.
 */
/// Exact selected passenger offers, optionally constrained to one received map cell.
pub(in crate::gameplay) fn actions(state:&GameState,selected:UnitId,point:Option<MapPoint>)->Vec<&LegalAction> {
    let Some(viewer)=state.viewer.as_ref() else {return Vec::new();};
    let Some(unit)=viewer.units.iter().find(|unit|UnitId::from_server_id(&unit.id)==selected) else {return Vec::new();};
    viewer.interface.legal_actions.iter().filter(|action| {
        action.route=="embark" && action.entity_id==unit.id && action.http_supported()
            && permitted(state,action)
            && point.is_none_or(|target| target_at(state,action)==Some(target))
    }).collect()
}
/// Unique owned free on-map identity; an advertised action cannot revive stale data.
fn free<'state>(state:&'state GameState,id:&str)->Option<&'state crate::gameplay::server::ServerUnitProjection> {
    owned(state,id).filter(|unit|!unit.tile_id.is_empty()&&clear_transport(unit))
}
/// Nonempty bounded unique string IDs, detached from display rows.
fn ids(value:&serde_json::Value)->Option<Vec<&str>> {
    let values=value.as_array().filter(|values|!values.is_empty()&&values.len()<=12_usize)?;
    let mut seen=BTreeSet::new();
    values.iter().map(|entry|entry.as_str().filter(|id|!id.is_empty()&&seen.insert(*id))).collect()
}
/// Both wire versions remain literal server offers; never synthesize a group payload.
fn permitted(state:&GameState,action:&LegalAction)->bool {
    let payload=&action.payload;
    let Some(passenger)=free(state,&action.entity_id) else {return false;};
    if payload.get("boarding_version").is_none() {
        return crate::gameplay::server::commands::shape(payload,&["unit_id","transport_id"],&[])
            && payload["unit_id"].as_str()==Some(passenger.id.as_str())
            && payload["transport_id"].as_str()==Some(action.target_id.as_str())
            && free(state,&action.target_id).is_some_and(|carrier|carrier.tile_id==passenger.tile_id);
    }
    if payload["boarding_version"].as_str()!=Some("ctp2-army-boarding-v1") {return false;}
    let Some(passengers)=ids(&payload["passenger_unit_ids"]) else {return false;};
    let Some(carriers)=ids(&payload["transport_ids"]) else {return false;};
    if !passengers.contains(&passenger.id.as_str()) || carriers.first().copied()!=Some(action.target_id.as_str()) {return false;}
    let army=payload["army_id"].as_str().filter(|id|!id.is_empty());
    let independent=payload["unit_id"].as_str().filter(|id|!id.is_empty());
    if army.is_some()==independent.is_some() || independent.is_some_and(|id|passengers.first().copied()!=Some(id)) {return false;}
    let selector=if army.is_some() {"army_id"}else{"unit_id"};
    if !crate::gameplay::server::commands::shape(payload,&["boarding_version",selector,"passenger_unit_ids","transport_ids"],&[]) {return false;}
    if let Some(army)=army {
        let Some(viewer)=state.viewer.as_ref() else {return false;};
        let current:BTreeSet<_>=viewer.units.iter().filter(|unit|unit.facts["army_id"].as_str()==Some(army)).map(|unit|unit.id.as_str()).collect();
        if current!=passengers.iter().copied().collect() {return false;}
    }
    let space=carriers.iter().try_fold(0_u64,|total,id| {
        let carrier=free(state,id)?;
        let capacity=carrier.facts["cargo_capacity"].as_u64()?;
        let count=u64::try_from(manifest(state,id)?.len()).ok()?;
        let remaining=capacity.checked_sub(count).filter(|remaining|*remaining>0_u64)?;
        total.checked_add(remaining)
    });
    passengers.iter().all(|id|free(state,id).is_some_and(|unit|unit.tile_id==passenger.tile_id)&&!carriers.contains(id))
        && space.is_some_and(|space|u64::try_from(passengers.len()).is_ok_and(|count|space>=count))
        && target_at(state,action).is_some()
}
/// All selected carriers must share one unique fresh received tile.
fn target_at(state:&GameState,action:&LegalAction)->Option<MapPoint> {
    let viewer=state.viewer.as_ref()?;
    let carriers=if action.payload.get("boarding_version").is_some() {ids(&action.payload["transport_ids"])?}else{vec![action.payload["transport_id"].as_str()?]};
    let mut target=None;
    for id in carriers {
        let carrier=free(state,id)?;
        let mut tiles=viewer.tiles.iter().filter(|tile|tile.id==carrier.tile_id);
        let tile=tiles.next()?;
        if tile.stale||tiles.next().is_some() {return None;}
        let point=MapPoint::new(tile.x,tile.y);
        if target.is_some_and(|previous|previous!=point) {return None;}
        target=Some(point);
    }
    target
}

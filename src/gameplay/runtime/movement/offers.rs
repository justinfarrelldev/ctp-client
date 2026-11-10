//! One current adjacent execution offer, never an inferred route or local mask kernel.
use crate::gameplay::{model::{GameState,MapPoint,NetworkStatus,PlayerId,UnitId,topology::Topology},server::commands};

/// Whether this exact current viewer authorizes a single immediate neighbor step.
pub(in crate::gameplay::runtime) fn current_move(state:&GameState,id:UnitId,target:MapPoint)->bool {
    /* Released ctp2_source/ctp2_code/ui/aui_ctp2/SelItem.cpp::SelectedItem::
     * SetDrawablePathDest/UnitAstar::FindPath and gfx/tilesys/TileHighlight.cpp::
     * TiledMap::DrawLegalMove supply real engine admission, not a straight line.
     * controlpanelwindow.cpp::OrderDeliveryUpdate and installed civ3.ldl::
     * CivMouse.cursor1 (UC002,21/21) establish the unchanged valid Move cursor.
     * Current server internal/gameplay/visibility/visibility.go::moveActions ->
     * projectedCanEnter shares rules/movement_permission.go's complete source
     * masks/own-city/road/owner-wonder policy with execution/retained planning.
     * Trust ONE exact current advertised step, not generic sea/land, copied
     * mask arithmetic, tile costs, endpoint intent or guessed group membership.
     * It certifies no multi-leg route/turn count; absent quotes stay UNKNOWN
     * until the separately versioned route-preview contract exists.
     */
    if !state.authoritative||state.network!=NetworkStatus::Ready||state.selected_unit!=Some(id) {return false;}
    let Some(unit)=state.units.iter().find(|unit|unit.id==id&&unit.alive&&unit.owner==PlayerId::Human) else {return false;};
    if Topology::from_state(state).is_none_or(|topology|topology.distance(unit.position,target)!=1_u16) {return false;}
    let Some(viewer)=state.viewer.as_ref().filter(|viewer|viewer.interface.contract.as_ref().is_some_and(|contract|contract.version==2_u32)) else {return false;};
    let Some(owner)=state.roster.viewer() else {return false;};
    let mut sources=viewer.units.iter().filter(|source|UnitId::from_server_id(&source.id)==id);
    let Some(source)=sources.next().filter(|source|source.owner_id==owner&&source.facts["stale"].as_bool()!=Some(true)&&source.facts["transport_id"].as_str().is_none_or(str::is_empty)) else {return false;};
    if sources.next().is_some() {return false;}
    let mut tiles=viewer.tiles.iter().filter(|tile|tile.x==target.x&&tile.y==target.y);let Some(tile)=tiles.next().filter(|tile|!tile.stale&&!tile.id.is_empty()) else {return false;};if tiles.next().is_some() {return false;}
    if !viewer.tiles.iter().any(|origin|origin.id==source.tile_id&&!origin.stale&&origin.x==unit.position.x&&origin.y==unit.position.y) {return false;}
    let mut actions=viewer.interface.legal_actions.iter().filter(|action|action.route=="move"&&action.entity_id==source.id&&action.target_id==tile.id);
    let Some(action)=actions.next() else {return false;};if actions.next().is_some() {return false;}
    action.command=="move-unit"&&commands::shape(&action.payload,&["unit_id","path"],&[])&&action.payload["unit_id"].as_str()==Some(source.id.as_str())&&action.payload["path"].as_array().is_some_and(|path|path.len()==1_usize&&path[0_usize].as_str()==Some(tile.id.as_str()))&&commands::valid(viewer,"move",&action.payload)
}

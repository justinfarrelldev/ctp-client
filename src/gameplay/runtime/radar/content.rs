//! Exact observed radar contents; no routes, contacts or ownership inferred from hidden state.
use super::{Projection,sampling::{Cell,Kernel}};
use alloc::{collections::{BTreeMap,BTreeSet},sync::Arc};
use crate::gameplay::{assets::{player_colors::{PlayerPalette,radar::RadarPalette},tile::PixelFormat},model::{GameState,FogState,MapPoint,MapTile,PlayerId,topology::Topology},server::{ServerTileProjection,roster::PlayerRoster},shared_vec::Stamp};

/// Owner identity and its explicit display color; empty owner means observed neutral.
#[derive(PartialEq,Eq)]
struct Owner {
    /// Exact public/remembered identifier, not a guessed country or palette slot.
    id:String,
    /// Neutral has no painted border; unknown display slots use explicit neutral art fallback.
    rgb:Option<[u8;3]>,
}
/// Cargo/stale descriptors cannot become map contacts even if a malformed DTO keeps a tile.
fn current_contacts(state:&GameState)->Option<BTreeSet<crate::gameplay::model::UnitId>> {
    state.viewer.as_ref().map_or_else(||state.authoritative.then(BTreeSet::new),|viewer|Some(viewer.units.iter().filter(|unit|unit.facts["stale"].as_bool()!=Some(true)&&unit.facts["transport_id"].as_str().is_none_or(str::is_empty)).map(|unit|crate::gameplay::model::UnitId::from_server_id(&unit.id)).collect()))
}

/// Only data that actually participates in the bounded source chart.
pub(in crate::gameplay::runtime) struct Contents {
    /// Public geometry/filter determine sampled cell addresses, never game permissions.
    projection:Projection,
    /// Original source filter flag, not global SDL/UI scale.
    filter:bool,
    /// Cell dependencies of the bounded plot, including actual filter taps and border adjacency.
    points:Arc<BTreeSet<MapPoint>>,
    /// Known visible contacts and known cities, city priority over unit.
    contacts:BTreeMap<MapPoint,Cell>,
    /// Only sampled observed owner identities, never a complete hidden-world roster.
    owners:Arc<BTreeMap<MapPoint,Owner>>,
    /// Non-owning plain-model witness for visibility/dimensions.
    model:Stamp<MapTile>,
    /// Non-owning original owner-observation witness.
    observations:Option<Stamp<ServerTileProjection>>,
    /// Canonical lookup row stride independent of the public projection.
    dimensions:(u16,u16),
    /// Exact display slot roster used while expanding owner colors.
    roster:PlayerRoster,
    /// Owner proof is valid only while that layer remains enabled.
    borders:bool,
}
impl PartialEq for Contents {
    fn eq(&self,other:&Self)->bool {self.projection==other.projection&&self.filter==other.filter&&self.contacts==other.contacts&&(Arc::ptr_eq(&self.owners,&other.owners)||self.owners==other.owners)}
}
impl Eq for Contents {}
impl Contents {
    /// Capture actual drawable metadata; immutable-array witnesses avoid repeated world scans.
    pub(in crate::gameplay::runtime) fn capture(previous:Option<&Self>,state:&GameState,projection:Projection,players:Option<&PlayerPalette>,palette:Option<&RadarPalette>,format:PixelFormat)->Self {
        /* Released ctp2_source/ctp2_code/ui/aui_ctp2/radarmap.cpp::RadarMap::{RadarTileColor,
         * RadarTileBorderColor,RadarTileBorder,RenderMap,RenderTrade} and
         * radarwindow.cpp::*ToggleButtonActionCallback establish cities before
         * units, owner colors, selected-city COLOR_RED, knowledge gates and
         * borders/trade after filtering. controlpanel.ldl::RadarWindow.TopBorder
         * Button1..6 holds independent source flags. Source GetTopRadarUnit may
         * reveal radar contacts; this client draws ONLY actually supplied current
         * visible units, never guesses radar detections, foreign cargo or hidden
         * ownership. Remembered cities/owners use received observations only.
         * The original remembered terrain-off live-world query and explored-cell
         * canonical trade census are intentionally NOT copied (privacy bugs).
         * Current trade DTOs supply endpoints, not route cells: no invented
         * straight yellow routes. Borders separate known canonical neighbors in
         * the server's Cartesian topology, adapted to the same source chart;
         * unknown/unsupported ownership never becomes neutral territory.
         */
        let preferences=state.filters.radar_options;let filter=preferences.filter;let dimensions=(state.width,state.height);
        let points=previous.filter(|old|old.projection==projection&&old.filter==filter).map_or_else(|| {
            let mut points=BTreeSet::new();let plot=projection.plot();
            for y in plot.y()..plot.bottom() {for x in plot.x()..plot.right() {if let Some(kernel)=Kernel::new(projection,x,y,filter) {for (point,weight) in kernel.taps() {if weight>0_u64 {points.insert(point);}}}
                if let Some(point)=projection.tile_at(x,y) {points.insert(point);}}}
            Arc::new(points)
        },|old|Arc::clone(&old.points));
        let color=|owner:&PlayerId|owner.color_slot(&state.roster).and_then(|slot|players?.color(slot,format,false));
        let mut contacts=BTreeMap::new();
        if preferences.units {let current=current_contacts(state);for unit in state.units.iter().filter(|unit|unit.alive&&current.as_ref().is_none_or(|current|current.contains(&unit.id))&&points.contains(&unit.position)&&state.tile(unit.position).is_some_and(|tile|tile.fog==FogState::Visible)) {let rgb=color(&unit.owner);contacts.entry(unit.position).or_insert_with(||Cell {rgb:rgb.unwrap_or([128_u8;3_usize]),native:rgb.is_some()});}}
        if preferences.cities {for city in state.cities.iter().filter(|city|points.contains(&city.position)&&state.tile(city.position).is_some_and(|tile|tile.fog!=FogState::Hidden)) {let rgb=if state.selected_city==Some(city.id) {palette.map(|palette|palette.selected_city(format))}else{color(&city.owner)};contacts.insert(city.position,Cell {rgb:rgb.unwrap_or([128_u8;3_usize]),native:rgb.is_some()});}}
        let previous_owners=previous.filter(|old|old.projection==projection&&old.filter==filter&&old.borders==preferences.borders&&old.dimensions==dimensions&&old.model.matches(&state.tiles)&&old.roster==state.roster&&match (old.observations.as_ref(),state.viewer.as_ref()) {(Some(stamp),Some(viewer))=>stamp.matches(&viewer.tiles),(None,None)=>true,(Some(_),None)|(None,Some(_))=>false});
        let owners=previous_owners.map_or_else(|| {
            let mut owners=BTreeMap::new();
            if preferences.borders {if let Some(viewer)=state.viewer.as_ref() {for tile in &viewer.tiles {let point=MapPoint::new(tile.x,tile.y);if points.contains(&point)&&state.tile(point).is_some_and(|model|model.fog!=FogState::Hidden) {if let Some(owner)=tile.owner_id.as_ref() {let rgb=if owner.is_empty() {None}else{Some(PlayerId::observed_color_slot(owner,&state.roster).and_then(|slot|players?.color(slot,format,false)).unwrap_or([128_u8;3_usize]))};owners.insert(point,Owner{id:owner.clone(),rgb});}}}}}
            previous.filter(|old|old.owners.as_ref()==&owners).map_or_else(||Arc::new(owners),|old|Arc::clone(&old.owners))
        },|old|Arc::clone(&old.owners));
        Self {projection,filter,points,contacts,owners,model:state.tiles.stamp(),observations:state.viewer.as_ref().map(|viewer|viewer.tiles.stamp()),dimensions,roster:state.roster.clone(),borders:preferences.borders}
    }
    /// Contact override already passed the current visibility/known-city gate.
    pub(in crate::gameplay::runtime) fn contact(&self,point:MapPoint)->Option<Cell> {self.contacts.get(&point).copied()}
    /// All actually sampled source addresses, not every world cell.
    pub(in crate::gameplay::runtime) fn points(&self)->impl Iterator<Item=MapPoint>+'_ {self.points.iter().copied()}
    /// One source-width owner edge after filtering; never close a false physical seam.
    pub(in crate::gameplay::runtime) fn border(&self,state:&GameState,x:i32,y:i32)->Option<[u8;3]> {
        let point=self.projection.tile_at(x,y)?;state.tile(point).filter(|tile|tile.fog!=FogState::Hidden)?;let owner=self.owners.get(&point)?;let rgb=owner.rgb?;let topology=Topology::from_state(state)?;
        for (dx,dy) in [(-1_i32,0_i32),(1_i32,0_i32),(0_i32,-1_i32),(0_i32,1_i32)] {
            let Some(other)=self.projection.tile_at(x.saturating_add(dx),y.saturating_add(dy)) else {continue;};
            if other!=point&&state.tile(other).is_some_and(|tile|tile.fog!=FogState::Hidden)&&topology.distance(point,other)==1_u16&&self.owners.get(&other).is_some_and(|neighbor|neighbor.id!=owner.id) {return Some(rgb);}
        }None
    }
}

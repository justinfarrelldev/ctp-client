//! Exact non-ground map facts used by the current painters, never a canonical DTO.
use alloc::sync::Arc;
use crate::gameplay::{model::{GameState,MapPoint,MapTile,PlayerId,planning::TurnBoundary},runtime::{MovementInputState,textures::GameplayTextures},shared_vec::Stamp,ui_model::InGameUiModel};
use sdl2::pixels::Color;

/* Released ctp2_source/ctp2_code/gfx/tilesys/tiledmap.cpp::RepaintTiles separates
 * GoodActor/CityActor/UnitActor from retained ground; gfx/spritesys/goodactor.cpp::
 * GoodActor::Draw and gfx/tilesys/tiledraw.cpp::TiledMap::DrawCityNames supply
 * resource/observed-city sprite and caption dependencies (no LDL controls).
 * ui/aui_ctp2/SelItem.cpp::SetSelectCity and TileHighlight.cpp::DrawCityRadius/
 * DrawLegalMove own source brackets/radius/path overlays. These private values
 * describe the EXISTING modern painters only: exact observed gates/source art/
 * player palette, approved own-production caption extension, server-unquoted
 * destination labels versus explicit local-preview turn markers. No inferred
 * hidden geography, new art/layout/scaling/input/commands or partial world DTO.
 */
/// Complete current source envelope across all supported periodic camera copies.
/// Uncertain small/dense targets remain conservative; no new scaling is inferred.
pub(in crate::gameplay::runtime) fn actor_visible(textures:&GameplayTextures<'_>,camera:&super::super::Camera,pose:super::super::animation::ActorPose,visual:Option<super::super::textures::units::probe::Visual>,fortified:bool,selected:bool,output:(u32,u32))->bool {
    let extent=crate::gameplay::display::map_size();if output!=extent||extent.0<800_u32||extent.1<600_u32 {return true;}
    let bounds=super::actors::bounds::possible(textures,camera,pose,visual,fortified,selected);let screen=sdl2::rect::Rect::new(0_i32,0_i32,extent.0,extent.1);let origin=camera.tile_to_screen(MapPoint::new(0_u16,0_u16));
    camera.copies().iter().any(|instance| {let shifted=instance.tile_to_screen(MapPoint::new(0_u16,0_u16));sdl2::rect::Rect::new(bounds.x().saturating_add(shifted.0.saturating_sub(origin.0)),bounds.y().saturating_add(shifted.1.saturating_sub(origin.1)),bounds.width(),bounds.height()).has_intersection(screen)})
}

/// Full non-ground static map composition, independently of actor animation/HUD.
#[derive(PartialEq,Eq)]
pub(in crate::gameplay::runtime) struct Map {
    /// Current visible city bodies and optional source caption values.
    cities:Vec<City>,
    /// Sparse currently admitted resource actors, with non-owning owner validation.
    goods:Goods,
    /// Original selectable own-city ring, not any stale arbitrary selected ID.
    selected_city:Option<MapPoint>,
    /// Current known-cell original settler-radius diamonds.
    settlement:Vec<MapPoint>,
    /// Authoritative destination styling never invents quoted green routes/turns.
    authoritative:bool,
    /// Existing explicit local-preview turn labels, never multiplayer estimates.
    turns:Vec<TurnBoundary>,
}
/// Current observed city body/caption decisions in canonical existing painter order.
#[derive(PartialEq,Eq)]
struct City {
    /// Actual canonical placement; body order derives deterministically from it.
    point:MapPoint,
    /// Existing body sprite choice and caption population availability.
    population:u32,
    /// Existing original water-family body selector.
    water:bool,
    /// Exact remembered shade, independent of preference for ground fog.
    explored:bool,
    /// Existing original era identity, absent retains actual fallback.
    age:Option<String>,
    /// Source captions are entirely absent when the current names switch is off.
    caption:Option<Caption>,
}
/// Actual native caption text/background values, including admitted production forecast.
#[derive(PartialEq,Eq)]
struct Caption {
    /// Exact current/remembered or explicit-preview name, including source capital star.
    name:String,
    /// Unknown versus actual positive population text is independent of body fallback.
    population:String,
    /// Exact localized current first build item and admitted turns, if available.
    production:Option<String>,
    /// Current received player's original normal/dark palette color.
    color:Color,
}
/// Same row-major model values can prove unchanged resource cells without a world scan.
struct Goods {
    /// Non-owning weak witness; all mutable model access dissociates it.
    source:Stamp<MapTile>,
    /// Canonical lookup row stride/bounds and optional public prefix minimum.
    domain:((u16,u16),Option<(i64,i64)>,bool),
    /// Sparse source painter order; arbitrary terrain/units/unknown facts stay outside.
    cells:Arc<[Good]>,
}
impl PartialEq for Goods {fn eq(&self,other:&Self)->bool {self.cells==other.cells}}
impl Eq for Goods {}
/// One actual permitted original resource sprite dependency.
#[derive(PartialEq,Eq)]
struct Good {
    /// Canonical origin, not repeated camera-period identity.
    point:MapPoint,
    /// Current explicit installed/canonical resource type, never inferred from terrain.
    id:String,
    /// Same existing remembered resource-pixel shade.
    explored:bool,
}
impl Map {
    /// Borrowed value inspection never formats unrelated reports or measures any text.
    pub(in crate::gameplay::runtime) fn capture(previous:Option<&Self>,textures:&GameplayTextures<'_>,state:&GameState,ui:&InGameUiModel,input:&MovementInputState)->Self {
        let cities=state.cities.iter().filter(|city|super::cities::visible(state,city)).map(|city| {
            let source=super::cities::source(state,city);let tile=state.tile(city.position);
            let caption=state.filters.city_names.then(|| {
                let name=if state.authoritative {source.and_then(|source|source.facts["name"].as_str()).filter(|name|!name.is_empty()).unwrap_or("—")}else{city.name.as_str()};
                let name=if source.is_some_and(|source|source.art.as_ref().is_some_and(|art|art.capital)) {format!("{name} *")}else{name.to_owned()};
                let production=(city.owner==PlayerId::Human).then(||source.and_then(|source|source.facts["queue"].as_array()).and_then(|queue|queue.first()).and_then(|item|item["id"].as_str()).map(|item| {
                    let label=ui.management.book.label(item);let label=if label==item {item.trim_start_matches("UNIT_").trim_start_matches("IMPROVE_").replace('_'," ")}else{label.to_owned()};
                    let turns=source.zip(state.viewer.as_ref()).map(|(source,viewer)|crate::gameplay::ui_model::observed::production(source,viewer.revision)).filter(|turns|turns!="—");
                    if let Some(turns)=turns {format!("{label} {turns}")}else{label}
                })).flatten();
                Caption {name,population:source.filter(|source|source.population>0_u32).map_or_else(||"—".to_owned(),|source|source.population.to_string()),production,color:textures.player_color(state,&city.owner,tile.is_some_and(|tile|tile.fog==crate::gameplay::model::FogState::Explored))}
            });
            City {point:city.position,population:source.map_or(1_u32,|source|source.population),water:tile.is_some_and(|tile|tile.terrain==crate::gameplay::model::TerrainKind::Water),explored:tile.is_some_and(|tile|tile.fog==crate::gameplay::model::FogState::Explored),age:source.and_then(|source|source.art.as_ref()).map(|art|art.age_id.clone()),caption}
        }).collect();
        Self {cities,goods:Goods::capture(previous.map(|previous|&previous.goods),state),selected_city:state.selected_city.and_then(|id|crate::gameplay::model::selection::selectable_city(state,id)).map(|city|city.position),settlement:super::actors::settlement_preview_points(state),authoritative:state.authoritative,turns:if state.authoritative||input.planned_path_origin().is_none() {Vec::new()}else{input.active_unit().map_or_else(Vec::new,|id|crate::gameplay::model::planning::turn_boundaries(state,id,input.planned_path()))}}
    }
}
impl Goods {
    /// Exact immutable-source reuse or a sparse current visibility-safe rescan.
    fn capture(previous:Option<&Self>,state:&GameState)->Self {
        let domain=((state.width,state.height),state.viewer.as_ref().and_then(|viewer|viewer.interface.world.as_ref()).map(|world|(world.min_x,world.min_y)),state.filters.fog_of_war);
        let cells=previous.filter(|previous|previous.domain==domain&&previous.source.matches(&state.tiles)).map_or_else(||Arc::from(super::super::view::painter_order(state.width,state.height).filter_map(|point| {
            let tile=state.tile(point).filter(|tile|tile.fog!=crate::gameplay::model::FogState::Hidden)?;
            Some(Good {point,id:tile.good_id.clone()?,explored:state.filters.fog_of_war&&tile.fog==crate::gameplay::model::FogState::Explored})
        }).collect::<Vec<_>>()),|previous|Arc::clone(&previous.cells));
        Self {source:state.tiles.stamp(),domain,cells}
    }
}

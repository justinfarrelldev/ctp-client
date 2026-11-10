//! Exact desired radar field independent of native publication and server revisions.
use alloc::sync::Arc;
use super::{TerrainCache,color};
use crate::gameplay::{model::{GameState,MapPoint,MapTile},runtime::{Camera,radar::{Projection,content::Contents,sampling::Cell,viewport::ViewRect}},shared_vec::Stamp};
use sdl2::rect::Rect;

/* Released ctp2_source/ctp2_code/ui/aui_ctp2/radarmap.cpp::RadarMap::{RadarTileColor,RenderMap,
 * RenderTileBorder,UpdateMap,RenderViewRect,DrawThis}, installed controlpanel.ldl::
 * RadarWindow.{RadarMap,TopBorder.Button1..6} define the same source field used
 * by native painting. Root demand must include actual filter-parent colors,
 * authorized contacts/known-owner edges and original switch state, not only main
 * map chunks. Current renderer metadata is immutable; model/observation weak
 * witnesses prove unchanged values, never authority by address/revision/TTL.
 * Yellow selected marker remains the explicit existing client addition.
 */
/// Exact desired radar data, not a claim that its native upload succeeded.
pub(in crate::gameplay::runtime) struct Inputs {
    /// Actual public source chart geometry.
    projection:Projection,
    /// Bounded actual sample colors and packing provenance, not a full world.
    colors:Arc<[(MapPoint,Cell)]>,
    /// Sanitized source contacts/owners, including safe immutable sampling metadata.
    content:Arc<Contents>,
    /// Exact existing selected-unit overlay rectangle.
    marker:Option<Rect>,
    /// Current real white edges/open wrap fragments.
    views:Vec<ViewRect>,
    /// Non-owning exact raw-model witness.
    owner:Stamp<MapTile>,
    /// Actual canonical lookup dimensions.
    dimensions:(u16,u16),
    /// Color mode cannot hide behind unchanged canonical model ownership.
    terrain:bool,
}
impl PartialEq for Inputs {
    fn eq(&self,other:&Self)->bool {self.projection==other.projection&&(Arc::ptr_eq(&self.colors,&other.colors)||self.colors==other.colors)&&self.content==other.content&&self.marker==other.marker&&self.views==other.views}
}
impl Eq for Inputs {}
impl Inputs {
    /// Reuse exact values or read only currently sampled parents; no inverse loop when warm.
    pub(super) fn capture(cache:&TerrainCache<'_>,previous:Option<&Self>,state:&GameState,camera:&Camera)->Option<Self> {
        if !state.filters.radar||state.filters.radar_options.minimized {return None;}
        let projection=Projection::new(state)?;let dimensions=(state.width,state.height);
        let content=Arc::new(Contents::capture(previous.map(|old|old.content.as_ref()).or_else(||cache.source.as_ref().map(|source|source.content.as_ref())),state,projection,cache.players.as_ref(),cache.palette.as_ref(),cache.format));
        let colors=previous.filter(|old|old.projection==projection&&old.dimensions==dimensions&&old.owner.matches(&state.tiles)&&old.terrain==state.filters.radar_options.terrain&&old.content==content).map_or_else(||Arc::from(content.points().map(|point|(point,color(state,point,cache.palette.as_ref(),cache.format,&content))).collect::<Vec<_>>()),|old|Arc::clone(&old.colors));
        Some(Self {projection,colors,content,marker:crate::gameplay::runtime::render::radar::marker(state,projection),views:projection.viewports(camera),owner:state.tiles.stamp(),dimensions,terrain:state.filters.radar_options.terrain})
    }
}

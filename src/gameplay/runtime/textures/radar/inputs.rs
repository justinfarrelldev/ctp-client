//! Exact independent radar pixels in root demand, without any texture upload/paint.
use alloc::{collections::BTreeSet,sync::Arc};
use super::{TerrainCache,Rgb,color};
use crate::gameplay::{model::{GameState,MapPoint,MapTile},runtime::{Camera,radar::{Projection,viewport::ViewRect}},shared_vec::Stamp};
use sdl2::rect::Rect;

/* Released ctp2_source/ctp2_code/ui/aui_ctp2/radarmap.cpp::RadarMap::{RenderMap,RenderTile,UpdateMap,
 * RenderViewRect,DrawThis}, installed controlpanel.ldl::RadarWindow.RadarMap,
 * and the existing retained TerrainCache define the same174x174 inverse-sampled
 * chart and white view bounds. A main-map-offscreen tile may STILL change these
 * pixels. Root demand must compare their exact sampled RGB, not just ordinary
 * HUD labels or main-map chunk damage. The existing yellow selected marker is
 * an explicit client integration addition. Reuse the SAME color/marker/projection
 * helpers, with no new geometry, visibility rules, scaling or canonical facts.
 */
/// Desired exact chart colors/overlays, separate from successfully uploaded textures.
pub(in crate::gameplay::runtime) struct Inputs {
    /// Exact current public domain and original plot placement.
    projection:Projection,
    /// Distinct actually sampled cells/colors; no full world or hidden fact ownership.
    colors:Arc<[(MapPoint,Rgb)]>,
    /// Existing selected marker's exact known-cell rectangle.
    marker:Option<Rect>,
    /// Existing exact wrapped white map-view rectangles.
    views:Vec<ViewRect>,
    /// Non-owning proof that plain model cells did not mutate since validation.
    owner:Stamp<MapTile>,
    /// Model lookup row stride/bounds are independent of public domain extents.
    dimensions:(u16,u16),
}
impl PartialEq for Inputs {
    fn eq(&self,other:&Self)->bool {self.projection==other.projection&&self.colors==other.colors&&self.marker==other.marker&&self.views==other.views}
}
impl Eq for Inputs {}
impl Inputs {
    /// Reuse immutable exact values or resample only existing distinct cell dependencies.
    pub(super) fn capture(cache:&TerrainCache<'_>,previous:Option<&Self>,state:&GameState,camera:&Camera)->Option<Self> {
        if !state.filters.radar {return None;}let projection=Projection::new(state)?;let dimensions=(state.width,state.height);
        let colors=previous.filter(|old|old.projection==projection&&old.dimensions==dimensions&&old.owner.matches(&state.tiles)).map_or_else(|| {
            let points:Vec<_>=previous.filter(|old|old.projection==projection).map_or_else(|| {
                if cache.projection==Some(projection)&&!cache.samples.is_empty() {cache.samples.iter().map(|&(point,_rgb)|point).collect()}else {
                    let plot=projection.plot();(plot.y()..plot.bottom()).flat_map(|y|(plot.x()..plot.right()).filter_map(move|x|projection.tile_at(x,y))).collect::<BTreeSet<_>>().into_iter().collect()
                }
            },|previous|previous.colors.iter().map(|&(point,_rgb)|point).collect());
            Arc::from(points.into_iter().map(|point|(point,color(state,point))).collect::<Vec<_>>())
        },|previous|Arc::clone(&previous.colors));
        Some(Self {projection,colors,marker:crate::gameplay::runtime::render::radar::marker(state,projection),views:projection.viewports(camera),owner:state.tiles.stamp(),dimensions})
    }
}

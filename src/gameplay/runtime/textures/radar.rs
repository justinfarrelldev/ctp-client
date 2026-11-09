//! Renderer-owned retained terrain, independent of radar marker motion.
use crate::gameplay::{
    GameplayError,
    model::{FogState, GameState, MapPoint},
    runtime::radar::Projection,
    runtime_error,
};
use alloc::collections::BTreeMap;
use sdl2::{
    pixels::PixelFormatEnum,
    render::{Texture, TextureCreator},
    surface::Surface,
    video::WindowContext,
};

/// Safe native reuse/publication and partial-upload invalidation.
mod upload;
/// Same exact sampled chart pixels in root frame demand, without GPU work.
pub(in crate::gameplay::runtime) mod inputs;

/// Exact RGB output dependency for a sampled cell; hidden facts never enter it.
type Rgb = [u8; 3];

/// One bounded chart texture and its distinct sampled-cell dependencies.
#[derive(Default)]
pub(super) struct TerrainCache<'texture> {
    /// Geometry includes public origin/extents and current logical radar placement.
    projection: Option<Projection>,
    /// Only distinct inverse-sampled cells, never the complete world or markers.
    samples: Vec<(MapPoint, Rgb)>,
    /// Opaque exact-size terrain, owned by the same creator as gameplay art.
    texture: Option<Texture<'texture>>,
    /// Non-owning exact validated model-array witness; never retain hidden tile values.
    source:Option<Source>,
}
/// Same immutable model values/domain/row stride prove the sampled RGB stayed equal.
struct Source {
    /// Plain owned `MapTile` values cannot mutate without breaking this weak witness.
    tiles:crate::gameplay::shared_vec::Stamp<crate::gameplay::model::MapTile>,
    /// Canonical row stride/bounds affect lookups independently of public radar extents.
    dimensions:(u16,u16),
}
impl Source {
    /// Record only allocation identity after successful exact pixel validation/publication.
    fn capture(state:&GameState)->Self {Self {tiles:state.tiles.stamp(),dimensions:(state.width,state.height)}}
    /// Complete proof needs the same lookup dimensions, not just the same array.
    fn matches(&self,state:&GameState)->bool {self.tiles.matches(&state.tiles)&&self.dimensions==(state.width,state.height)}
}

#[cfg(test)]
std::thread_local! {
    /// Per-test actual cell-color reads, independent of native timing/global state.
    static COLORS:core::cell::Cell<usize>=const {core::cell::Cell::new(0_usize)};
}
/// Returns/resets the current inert test's exact cell-read counter.
#[cfg(test)]
fn color_lookups(reset:bool)->usize {COLORS.with(|count|if reset {count.replace(0_usize)}else{count.get()})}

/// Preserve the existing radar's visible/remembered color and hidden/missing black.
fn color(state: &GameState, point: MapPoint) -> Rgb {
    #[cfg(test)]
    COLORS.with(|count|count.set(count.get().saturating_add(1_usize)));
    state
        .tile(point)
        .filter(|tile| tile.fog != FogState::Hidden)
        .map_or([0_u8; 3], |tile| tile.terrain.fallback_color().into())
}

impl<'texture> TerrainCache<'texture> {
    /// Returns whether actual inverse sampling and upload were necessary.
    pub(super) fn prepare(
        &mut self,
        creator: &'texture TextureCreator<WindowContext>,
        state: &GameState,
        projection: Projection,
    ) -> Result<bool, GameplayError> {
        /* Released ctp2_source/ctp2_code/ui/aui_ctp2/radarmap.cpp::RadarMap::
         * RenderMap retains m_mapSurface; DrawThis -> UpdateMap copies it then
         * overlays RenderViewRect.
         * RenderTile/GetVisiblePlayerToRender supply knowledge-gated terrain.
         * controlpanel.ldl::RadarWindow.RadarMap and runtime/radar.rs::Projection
         * establish the unchanged 174x174 Cartesian-adapted chart and inverse.
         * Retain that exact existing raster, not rescaled cell rectangles; use
         * explicit nearest sampling at integer UI raster densities so global
         * SDL quality hints cannot blend knowledge/color across cell edges. SDL
         * texture ownership is the modern equivalent of the retained surface;
         * markers/viewports remain live and are never baked into this texture.
         * Separating this client's selected-unit marker is an optimization of
         * its existing behavior; retail RenderTile also bakes other tile content
         * into m_mapSurface. No new radar features or filters are implied here.
         * Compare actual sampled output dependencies, not server revision or
         * pointer identity: same-revision fog/terrain/storage changes must work.
         * A warm frame checks distinct cells only, with no inverse pixel loop,
         * allocation, raster or upload. Hidden terrain changes remain invisible.
         */
        if self.current(state,projection) {
            return Ok(false);
        }
        let rect = projection.plot();
        let mut surface = Surface::new(rect.width(), rect.height(), PixelFormatEnum::RGBA32)
            .map_err(runtime_error)?;
        let pitch =
            usize::try_from(surface.pitch()).map_err(|error| runtime_error(error.to_string()))?;
        let mut samples = BTreeMap::new();
        surface.with_lock_mut(|pixels| {
            for (y, row) in (rect.y()..rect.bottom()).zip(pixels.chunks_exact_mut(pitch)) {
                for (x, pixel) in (rect.x()..rect.right()).zip(row.chunks_exact_mut(4_usize)) {
                    let rgb = projection.tile_at(x, y).map_or([0_u8; 3], |point| {
                        *samples.entry(point).or_insert_with(|| color(state, point))
                    });
                    pixel.copy_from_slice(&[rgb[0_usize], rgb[1_usize], rgb[2_usize], 255_u8]);
                }
            }
        });
        /* Released ui/aui_ctp2/radarmap.cpp::RadarMap::{RenderMap,UpdateMap,
         * DrawThis} retains m_mapSurface; controlpanel.ldl::RadarWindow.RadarMap
         * establishes the unchanged174x174 chart. Our received color change
         * recreated/deleted an SDL texture, measured3.552ms of a5.514ms radar
         * update. Reuse compatible native storage, NOT old colors/samples or
         * marker authority. This surface is explicitly opaque RGBA32; upload
         * all current bytes with their actual pitch and original blend/nearest
         * sampling. Other dimensions get a fully uploaded new candidate before
         * publication; a failed in-place update invalidates possibly partial
         * pixels so retry cannot mistake them for a warm chart. No geometry,
         * source inverse sampling, scaling, hidden facts or driver changes.
         */
        upload::publish(
            &mut self.texture,
            |texture| {
                let info = texture.query();
                info.width == rect.width()
                    && info.height == rect.height()
                    && info.format == PixelFormatEnum::RGBA32
            },
            || {
                creator
                    .create_texture_static(PixelFormatEnum::RGBA32, rect.width(), rect.height())
                    .map_err(|error| runtime_error(error.to_string()))
            },
            |texture| {
                texture.set_blend_mode(surface.blend_mode());
                surface
                    .with_lock(|pixels| texture.update(None, pixels, pitch))
                    .map_err(|error| runtime_error(error.to_string()))?;
                super::super::frame::texture_sampling(texture, false)
            },
        )?;
        self.samples = samples.into_iter().collect();
        self.projection = Some(projection);self.source=Some(Source::capture(state));
        Ok(true)
    }

    /// Inspect desired chart pixels separately from whether their GPU upload finished.
    pub(super) fn inputs(&self,previous:Option<&inputs::Inputs>,state:&GameState,camera:&crate::gameplay::runtime::Camera)->Option<inputs::Inputs> {inputs::Inputs::capture(self,previous,state,camera)}

    /// Compare only the exact already sampled output colors, never unrelated tile facts.
    pub(super) fn current(&mut self,state:&GameState,projection:Projection)->bool {
        if self.texture.is_none()||self.projection!=Some(projection) {return false;}
        /* MapTile has no interior mutable state. SharedVec's private Arc boundary
         * detaches/dissociates every writable reference, including the weak-only
         * case. Same validated allocation + exact dimensions/domain is therefore
         * unchanged actual input, not a revision/hash/raw-address guess. A new
         * owner still checks every previous sampled color; adopt its weak witness
         * only after that exact proof, even if no GPU upload was necessary.
         */
        if self.source.as_ref().is_some_and(|source|source.matches(state)) {return true;}
        let current=self.samples.iter().all(|&(point,previous)|color(state,point)==previous);
        if current {self.source=Some(Source::capture(state));}current
    }

    /// A radar-only damage update must follow a real painter with matching chart geometry.
    pub(super) fn is_prepared(&self, projection: Projection) -> bool {
        self.texture.is_some() && self.projection == Some(projection)
    }

    /// Borrows the last successfully prepared opaque raster.
    pub(super) const fn texture(&self) -> Option<&Texture<'texture>> {
        self.texture.as_ref()
    }
}

#[cfg(test)]
mod tests;

//! Renderer-owned retained terrain, independent of radar marker motion.
use alloc::collections::BTreeMap;
use crate::gameplay::{GameplayError, runtime_error, model::{FogState, GameState, MapPoint}, runtime::radar::Projection};
use sdl2::{pixels::PixelFormatEnum, render::{Texture,TextureCreator}, surface::Surface, video::WindowContext};

/// Exact RGB output dependency for a sampled cell; hidden facts never enter it.
type Rgb = [u8;3];

/// One bounded chart texture and its distinct sampled-cell dependencies.
#[derive(Default)]
pub(super) struct TerrainCache<'texture> {
    /// Geometry includes public origin/extents and current logical radar placement.
    projection:Option<Projection>,
    /// Only distinct inverse-sampled cells, never the complete world or markers.
    samples:Vec<(MapPoint,Rgb)>,
    /// Opaque exact-size terrain, owned by the same creator as gameplay art.
    texture:Option<Texture<'texture>>,
}

/// Preserve the existing radar's visible/remembered color and hidden/missing black.
fn color(state:&GameState,point:MapPoint)->Rgb {
    state.tile(point).filter(|tile|tile.fog!=FogState::Hidden).map_or([0_u8;3],|tile| {
        tile.terrain.fallback_color().into()
    })
}

impl<'texture> TerrainCache<'texture> {
    /// Returns whether actual inverse sampling and upload were necessary.
    pub(super) fn prepare(&mut self,creator:&'texture TextureCreator<WindowContext>,state:&GameState,projection:Projection)->Result<bool,GameplayError> {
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
        if self.texture.is_some() && self.projection==Some(projection) && self.samples.iter().all(|&(point,previous)|color(state,point)==previous) {return Ok(false);}
        let rect=projection.plot();
        let mut surface=Surface::new(rect.width(),rect.height(),PixelFormatEnum::RGBA32).map_err(runtime_error)?;
        let pitch=usize::try_from(surface.pitch()).map_err(|error|runtime_error(error.to_string()))?;
        let mut samples=BTreeMap::new();
        surface.with_lock_mut(|pixels| {
            for (y,row) in (rect.y()..rect.bottom()).zip(pixels.chunks_exact_mut(pitch)) {
                for (x,pixel) in (rect.x()..rect.right()).zip(row.chunks_exact_mut(4_usize)) {
                    let rgb=projection.tile_at(x,y).map_or([0_u8;3],|point|*samples.entry(point).or_insert_with(||color(state,point)));
                    pixel.copy_from_slice(&[rgb[0_usize],rgb[1_usize],rgb[2_usize],255_u8]);
                }
            }
        });
        let texture=creator.create_texture_from_surface(&surface).map_err(|error|runtime_error(error.to_string()))?;
        super::super::frame::texture_sampling(&texture,false)?;
        self.texture=Some(texture);
        self.samples=samples.into_iter().collect();
        self.projection=Some(projection);
        Ok(true)
    }

    /// A radar-only damage update must follow a real painter with matching chart geometry.
    pub(super) fn is_prepared(&self,projection:Projection)->bool {self.texture.is_some()&&self.projection==Some(projection)}

    /// Borrows the last successfully prepared opaque raster.
    pub(super) const fn texture(&self)->Option<&Texture<'texture>> {self.texture.as_ref()}
}

#[cfg(test)]
mod tests;

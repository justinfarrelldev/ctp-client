//! Renderer-owned terrain storage reserve, independent of world/visual keys.
use super::GameplayTextures;
use crate::gameplay::{
    assets::tile::{TILE_GRID_HEIGHT, TILE_PIXEL_WIDTH},
    runtime_error,
};
use alloc::vec::Vec;
use sdl2::{pixels::PixelFormatEnum, render::BlendMode};
/// Existing512-image budget plus its existing transactional candidate.
const RESERVE: usize = super::TERRAIN_CACHE_LIMIT.saturating_add(1_usize);
/// Native resource ownership, separate from canonical composed-image membership.
pub(super) struct Pool<T> {
    /// Bounded unused native slots, never image recipes or hidden map data.
    free: Vec<T>,
    /// One startup decision per renderer, including disabled/failed decisions.
    attempted: bool,
    /// Only a complete reserve may recycle native resources.
    ready: bool,
}
impl<T> Default for Pool<T> {
    fn default() -> Self {
        Self {
            free: Vec::new(),
            attempted: false,
            ready: false,
        }
    }
}
impl<T> Pool<T> {
    /// Optional renderer-startup allocation; ordinary lazy behavior is fallback.
    pub(super) fn prepare<E>(
        &mut self,
        enabled: bool,
        mut build: impl FnMut() -> Result<T, E>,
    ) -> Result<(), E> {
        if self.attempted {
            return Ok(());
        }
        self.attempted = true;
        if !enabled {
            return Ok(());
        }
        let mut free = Vec::with_capacity(RESERVE);
        for _ in 0_usize..RESERVE {
            free.push(build()?);
        }
        self.free = free;
        self.ready = true;
        Ok(())
    }
    /// Cold-only resource loan; warm cache hits never visit the storage reserve.
    pub(super) fn take(&mut self) -> Option<T> {
        self.free.pop()
    }
    /// Retire an evicted image's native owner without retaining its old recipe.
    pub(super) fn recycle(&mut self, image: Option<T>) {
        if let Some(image) = image {
            if self.ready && self.free.len() < RESERVE {
                self.free.push(image);
            }
        }
    }
}
/* Released ctp2_source/ctp2_code/gfx/tilesys/tiledmap.cpp::TiledMap::
 * RepaintTiles/ScrollMap retains terrain independently of unit movement.
 * This modern SDL storage reserve changes native lifetimes, never image keys,
 * alpha/pixels, hidden knowledge, world dependencies, sampler or painter order.
 * Cold native creation/deletion was measured at several ms per reveal. Reserve
 * the existing512 source images plus existing one transient candidate during
 * accelerated renderer startup (513*94*72*4=13,887,936 pixel bytes); return every
 * evicted native owner to this pool. One unused spare receives the complete
 * next image BEFORE cache admission, so failed upload cannot corrupt a retained
 * recipe. Safe SDL_UpdateTexture synchronizes queued reads before recycled
 * pixels change; never mutate native storage through a raw pointer. No
 * global/per-frame reserve retry, new thread, GPU readback or forced
 * backend/vendor. Software/missing creator/incomplete allocation keep ordinary
 * lazy resources, including the original error path when even that is unavailable.
 * Slot count is a client resource budget, not retail LDL or deferred UI scaling.
 */
impl GameplayTextures<'_> {
    /// Attempt optional fixed native storage once, before interactive frames.
    pub(in crate::gameplay::runtime) fn prepare_terrain_pool(&mut self, flags: u32) {
        let Some(creator) = self.creator else {
            return;
        };
        // SDL_render.h SDL_RENDERER_ACCELERATED; retain ordinary software path.
        let result = self.terrain_pool.prepare(flags & 2_u32 != 0_u32, || {
            creator
                .create_texture_static(
                    PixelFormatEnum::RGBA32,
                    u32::from(TILE_PIXEL_WIDTH),
                    u32::from(TILE_GRID_HEIGHT),
                )
                .map(|mut texture| {
                    texture.set_blend_mode(BlendMode::Blend);
                    texture
                })
                .map_err(|error| runtime_error(error.to_string()))
        });
        if let Err(error) = result {
            log::warn!("Optional native terrain reserve unavailable; using lazy uploads: {error}");
        }
    }
}
/// Pure native allocation/lifetime observations without SDL/files/services.
#[cfg(test)]
mod tests;

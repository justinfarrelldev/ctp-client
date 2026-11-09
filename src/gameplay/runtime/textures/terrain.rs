//! Exact composed terrain images with bounded incremental native ownership.
use super::{
    GameplayTextures, TERRAIN_CACHE_LIMIT, TerrainTextureKey, rivers, terrain_neighborhood,
    texture_from_rgba,
};
use crate::gameplay::{
    GameplayError,
    model::{FogState, GameState, MapPoint},
    runtime_error,
};
use alloc::collections::{BTreeMap, VecDeque};
use sdl2::render::Texture;

/* Released ctp2_source/ctp2_code/gfx/tilesys/tiledmap.cpp::RepaintTiles/ScrollMap
 * retain source terrain independently of actors. The existing client TileSet::
 * compose_with_river/neighborhood/fog key determines exactly the SAME pixels.
 * The512-image limit is our renderer resource budget, not retail LDL geometry.
 * Previously one capacity miss cleared every warm native texture: exploration
 * could trigger512 releases, repeated uploads and SDL queued-texture flushes.
 * Replace only the least-recent source after a successful cold build. Never use
 * actors, timestamps or revisions as visual keys, alter visibility, or enlarge
 * the retained budget. At most one cold candidate exists transiently before
 * admission, preserving the working inventory if composition/upload fails.
 */
/// Generic value ownership makes actual native release/admission policy testable
/// with fileless destructor stubs. Production values are renderer-owned textures.
pub(super) struct Cache<T> {
    /// Exact source-image identity and immutable owned value.
    images: BTreeMap<TerrainTextureKey, T>,
    /// One bounded identity per image, oldest first; no clocks to wrap/reset.
    order: VecDeque<TerrainTextureKey>,
}
impl<T> Default for Cache<T> {
    fn default() -> Self {
        Self {
            images: BTreeMap::new(),
            order: VecDeque::new(),
        }
    }
}
impl<T> Cache<T> {
    /// Actual retained source-image inventory, excluding unused native storage
    /// and a transient cold candidate.
    pub(super) fn len(&self) -> usize {
        self.images.len()
    }
    /// Direct-drop adapter keeps fileless native eviction/lifetime regressions
    /// exercising the same production admission core, without requiring a pool.
    #[cfg(test)]
    pub(super) fn get_or_try_insert(
        &mut self,
        key: TerrainTextureKey,
        build: impl FnOnce() -> Result<T, GameplayError>,
    ) -> Result<&T, GameplayError> {
        let (image, retired) = self.get_or_try_insert_with_evicted(key, build)?;
        drop(retired);
        Ok(image)
    }
    /// Warm access never invokes its provider. Successful cold admission lends
    /// one evicted native owner back for recycling; failure preserves the cache.
    pub(super) fn get_or_try_insert_with_evicted(
        &mut self,
        key: TerrainTextureKey,
        build: impl FnOnce() -> Result<T, GameplayError>,
    ) -> Result<(&T, Option<T>), GameplayError> {
        let mut retired = None;
        if !self.images.contains_key(&key) {
            let image = build()?;
            if self.len() >= TERRAIN_CACHE_LIMIT {
                let oldest = self.order.pop_front().ok_or_else(|| {
                    runtime_error("Composed terrain ownership order is unavailable".to_owned())
                })?;
                retired = self.images.remove(&oldest);
                if retired.is_none() {
                    return Err(runtime_error(
                        "Composed terrain ownership order is inconsistent".to_owned(),
                    ));
                }
            }
            self.images.insert(key, image);
        }
        if let Some(index) = self.order.iter().position(|old| *old == key) {
            self.order.remove(index);
        }
        self.order.push_back(key);
        self.images
            .get(&key)
            .map(|image| (image, retired))
            .ok_or_else(|| runtime_error("Completed terrain source was not retained".to_owned()))
    }
}
impl<'texture> GameplayTextures<'texture> {
    /// Returns a cached terrain texture using unchanged release-neighborhood rules.
    pub(in crate::gameplay::runtime) fn terrain_texture(
        &mut self,
        state: &GameState,
        point: MapPoint,
    ) -> Result<Option<&Texture<'texture>>, GameplayError> {
        if let Some(viewer) = state.viewer.as_ref() {
            self.observed.update(viewer);
        }
        self.prepared_terrain_texture(state, point)
    }
    /// Frame-only entry after exact observation dependencies were prepared once.
    pub(in crate::gameplay::runtime) fn prepared_terrain_texture(
        &mut self,
        state: &GameState,
        point: MapPoint,
    ) -> Result<Option<&Texture<'texture>>, GameplayError> {
        let (Some(tiles), Some(creator)) = (self.tiles.as_ref(), self.creator) else {
            return Ok(None);
        };
        let neighborhood = terrain_neighborhood(state, point);
        let variant = u32::from(point.x)
            .saturating_mul(17_u32)
            .saturating_add(u32::from(point.y).saturating_mul(31_u32));
        let number = tiles.select_tile(neighborhood, variant);
        let neighbors = [
            neighborhood[3_usize],
            neighborhood[1_usize],
            neighborhood[5_usize],
            neighborhood[7_usize],
        ];
        let river = rivers::piece(tiles, state, point, &self.observed);
        let explored = state.filters.fog_of_war
            && state
                .tile(point)
                .is_some_and(|tile| tile.fog == FogState::Explored);
        let key = (neighborhood[4_usize], number, neighbors, river, explored);
        let (texture, retired) = self.terrain.get_or_try_insert_with_evicted(key, || {
            let mut image =
                tiles.compose_with_river(neighborhood[4_usize], neighbors, number, river)?;
            if explored {
                crate::gameplay::assets::pixel::shade_explored(
                    &mut image.data,
                    tiles.format == crate::gameplay::assets::tile::PixelFormat::Rgb565,
                );
            }
            if let Some(mut texture) = self.terrain_pool.take() {
                texture
                    .update(None, &image.data, image.pitch)
                    .map_err(|error| runtime_error(error.to_string()))?;
                Ok(texture)
            } else {
                texture_from_rgba(creator, &image)
            }
        })?;
        self.terrain_pool.recycle(retired);
        Ok(Some(texture))
    }
}
/// Stub native lifetimes, cold-failure chronology and exact recipe identities.
#[cfg(test)]
mod tests;

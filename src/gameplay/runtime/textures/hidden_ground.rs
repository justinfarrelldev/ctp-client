//! Renderer-owned source-raster black masks, without any hidden-world inputs.
use super::texture_from_pixels;
use crate::gameplay::{
    GameplayError,
    assets::tile::{TILE_PIXEL_HEADROOM, TILE_PIXEL_HEIGHT, TILE_PIXEL_WIDTH},
    runtime_error,
};
use sdl2::{
    render::{Texture, TextureCreator},
    video::WindowContext,
};

/// Fixed native copy bound, not a retail geometry/animation/scaling constant.
const COPIES: u8 = 16_u8;
/// Two exact live resources and a bounded phase, independent of frame clocks.
pub(super) struct Cache<T> {
    /// Only the current magnification; no unbounded zoom/renderer history.
    mask: Option<Mask<T>>,
}
/// One source-identical pair; replacing it is transactional on provider success.
struct Mask<T> {
    /// Exact source raster expansion, including independent native X/Y density.
    magnification: (u32, u32),
    /// First unchanged pixel owner.
    first: T,
    /// Second unchanged pixel owner breaks only native geometry merging.
    second: T,
    /// Bounded0..31 request phase; there is no chronological counter overflow.
    phase: u8,
}
impl<T> Default for Cache<T> {
    fn default() -> Self {
        Self { mask: None }
    }
}
impl<T> Cache<T> {
    /// Warm requests perform no provider/allocation/upload. Failed cold pair
    /// creation preserves the complete working pair and its exact current phase.
    fn get(
        &mut self,
        magnification: (u32, u32),
        build: impl FnOnce() -> Result<(T, T), GameplayError>,
    ) -> Result<&T, GameplayError> {
        if self
            .mask
            .as_ref()
            .is_none_or(|mask| mask.magnification != magnification)
        {
            let (first, second) = build()?;
            self.mask = Some(Mask {
                magnification,
                first,
                second,
                phase: 0_u8,
            });
        }
        let mask = self.mask.as_mut().ok_or_else(|| {
            runtime_error("Completed hidden-ground pair was not retained".to_owned())
        })?;
        let first = mask.phase < COPIES;
        mask.phase = mask
            .phase
            .saturating_add(1_u8)
            .rem_euclid(COPIES.saturating_mul(2_u8));
        Ok(if first { &mask.first } else { &mask.second })
    }
}
/// Uploads two exact masks once per creator/magnification, then lends the next
/// fixed lane. Missing creators/unsupported densities keep original scanlines.
pub(super) fn retained<'texture, 'cache>(
    creator: Option<&'texture TextureCreator<WindowContext>>,
    slot: &'cache mut Cache<Texture<'texture>>,
    magnification: (u32, u32),
) -> Result<Option<&'cache Texture<'texture>>, GameplayError> {
    let Some(creator) = creator else {
        return Ok(None);
    };
    if !(1_u32..=12_u32).contains(&magnification.0) || !(1_u32..=12_u32).contains(&magnification.1)
    {
        return Ok(None);
    }
    slot.get(magnification, || build(creator, magnification))
        .map(Some)
}
/* Released ctp2_source/ctp2_code/gfx/tilesys/tiledmap.cpp::TiledMap::BlackTile
 * selects DrawBlackTile/DrawBlackScaledLow, not concealed terrain art.
 * gfx/tilesys/tiledraw.cpp::TiledMap::DrawBlackTile adds24px headroom and fills
 * black; preserve the existing client's complete clipped diamond, not retail's
 * partial-edge rejection. tileutils.cpp::tileutils_BorkifyTile establishes the
 * same94x48 staircase. Expand by existing zoom/integer native density BEFORE
 * upload: SDL software nearest stretching at3x otherwise shifts edge pixels.
 * No LDL control/scale/known-world art/visibility/painter changes.
 *
 * Modern native optimization: long identical-mask SDL geometry merges caused
 * measured scratch-target stalls, just like actor atlas runs. Two identical
 * masks alternate after16 requests, not a flush/dummy draw/reorder or driver
 * override. Matched actual received scenes35.147->19.221ms cold and25.978->11.683ms
 * changed; all16,384,000 pixels bytes exact. Keep original nearest/alpha/source
 * sampling. Only two current masks remain (max7,796,736 GPU pixel bytes at12x12),
 * with at most two transient replacement candidates before committing the pair.
 */
/// Builds one exact raster, uploading it twice without copying installed assets.
fn build<'texture>(
    creator: &'texture TextureCreator<WindowContext>,
    magnification: (u32, u32),
) -> Result<(Texture<'texture>, Texture<'texture>), GameplayError> {
    let width = usize::from(TILE_PIXEL_WIDTH);
    let headroom = usize::from(TILE_PIXEL_HEADROOM);
    let height = usize::from(TILE_PIXEL_HEIGHT);
    let sx = usize::try_from(magnification.0).map_or(1_usize, |value| value);
    let sy = usize::try_from(magnification.1).map_or(1_usize, |value| value);
    let pitch = width.saturating_mul(sx).saturating_mul(4_usize);
    let mut pixels = vec![
        0_u8;
        pitch
            .saturating_mul(headroom.saturating_add(height))
            .saturating_mul(sy)
    ];
    for row in 0_usize..height {
        let inset = if row < 24_usize {
            (23_usize.saturating_sub(row)).saturating_mul(2_usize)
        } else {
            row.saturating_sub(24_usize).saturating_mul(2_usize)
        };
        for sample_row in 0_usize..sy {
            for column in inset.saturating_mul(sx)..width.saturating_sub(inset).saturating_mul(sx) {
                let alpha = headroom
                    .saturating_add(row)
                    .saturating_mul(sy)
                    .saturating_add(sample_row)
                    .saturating_mul(pitch)
                    .saturating_add(column.saturating_mul(4_usize))
                    .saturating_add(3_usize);
                pixels[alpha] = 255_u8;
            }
        }
    }
    let upload = || -> Result<Texture<'texture>, GameplayError> {
        let texture = texture_from_pixels(
            creator,
            u32::from(TILE_PIXEL_WIDTH).saturating_mul(magnification.0),
            u32::from(TILE_PIXEL_HEADROOM)
                .saturating_add(u32::from(TILE_PIXEL_HEIGHT))
                .saturating_mul(magnification.1),
            &pixels,
            pitch,
        )?;
        super::super::frame::texture_sampling(&texture, false)?;
        Ok(texture)
    };
    Ok((upload()?, upload()?))
}
/// Fileless native ownership/phase, provider and resource-lifetime regressions.
#[cfg(test)]
mod tests;

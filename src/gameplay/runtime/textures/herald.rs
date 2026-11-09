//! Exact disjoint source herald/HP/flag pixels, retained on the owning renderer.
/// Synthetic alpha/metadata and native cache/resource/fallback regressions.
#[cfg(test)]
mod tests;
use super::{GameplayTextures, RgbaImage, Texture, art, texture_from_rgba};
use crate::gameplay::{GameplayError, asset_error, runtime_error};
use alloc::collections::BTreeMap;
use sdl2::{
    pixels::Color,
    rect::Rect,
    render::{BlendMode, Canvas},
    video::Window,
};

/* Released ctp2_source/ctp2_code/gfx/spritesys/UnitActor.cpp::
 * {DrawHerald,DrawStackingIndicator,DrawHealthBar} and gfx/tilesys/tileset.h::
 * MAPICON_HERALD*,MAPICON_FLAG use source masks/player color, not LDL styles.
 * Existing render/actors.rs keeps its source count/icon/shield anchor plus
 * previously present flag overlay (not newly claimed retail flag placement).
 * These existing regions are DISJOINT: herald y>=0; HP frame y=-4..-1;
 * flag ends y=-6. Copy their exact straight RGBA into separate atlas regions,
 * including128-alpha shadow mask pixels, without flattening over a backdrop.
 * One copy therefore preserves original blending on ANY destination and keeps
 * sprite -> herald/HP/flag -> selection and inter-actor painter order intact.
 * No sprite/shadow/animation/HP/privacy/geometry/resolution changes.
 * Only exact integer raster scales and opaque primitive blend modes use this
 * path; exceptional transforms retain the original individual painter.
 */
/// Fixed recipe count; never a per-actor/time/frame-timestamp cache.
const LIMIT: usize = 512_usize;
/// Independent 8 MiB upper bound even for an unexpected large installed icon.
const BYTE_LIMIT: usize = 8_usize * 1024_usize * 1024_usize;
/// Semantic source recipe; unknown HP is distinct from known empty/full health.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Key {
    /// Exact original herald/stack icon index.
    index: u16,
    /// Original player RGB, not observer identity or guessed palette.
    color: [u8; 3_usize],
    /// Already validated source pixel width/color, no inferred HP.
    health: Option<(u32, [u8; 3_usize])>,
}
/// One immutable source image and least-recently-used stamp.
struct Entry<'texture> {
    /// Exact source icon/health RGBA native texture.
    texture: Texture<'texture>,
    /// Flag top relative to the existing shield anchor.
    top: i32,
    /// Uploaded native source dimensions.
    size: (u32, u32),
    /// Accounted RGBA storage, excluding SDL's small object overhead.
    bytes: usize,
    /// Renderer-local monotonic use stamp.
    last: u64,
}
/// Renderer-local bounded recipes; never an actor/world or authorization cache.
#[derive(Default)]
pub(super) struct Cache<'texture> {
    /// Exact recipe identity; different renderers never share SDL textures.
    entries: BTreeMap<Key, Entry<'texture>>,
    /// Total live RGBA texture budget.
    bytes: usize,
    /// Deterministic LRU clock, reset only at actual exhaustion.
    clock: u64,
    /// Actual map herald/flag native texture-copy submissions in fileless tests.
    #[cfg(test)]
    copies: u64,
    /// Successful retained recipe uploads, never inferred from render calls.
    #[cfg(test)]
    uploads: u64,
}
/// Existing standalone recipe oracle remains available to its fileless regressions.
#[cfg(test)]
pub(in crate::gameplay::runtime) fn draw(canvas:&mut Canvas<Window>,textures:&mut GameplayTextures<'_>,index:u16,player_color:Color,origin:(i32,i32),health:impl FnOnce(u32)->Option<(u32,Color)>)->Result<bool,GameplayError> {
    draw_with_atlas(canvas,textures,index,player_color,(origin,1_u32),health,None)
}
/// Retain source-equivalent pixels, optionally sharing the actor's native page.
pub(in crate::gameplay::runtime) fn draw_with_atlas<'texture>(
    canvas: &mut Canvas<Window>,
    textures: &mut GameplayTextures<'texture>,
    index: u16,
    player_color: Color,
    origin: ((i32, i32),u32),
    health: impl FnOnce(u32) -> Option<(u32, Color)>,
    atlas:Option<&mut super::actor_atlas::Cache<'texture>>,
) -> Result<bool, GameplayError> {
    let scale = canvas.scale();
    if !integer_scale(scale.0)
        || !integer_scale(scale.1)
        || !matches!(canvas.blend_mode(), BlendMode::None | BlendMode::Blend)
    {
        return Ok(false);
    }
    let (Some(creator), Some(herald), Some(flag)) = (
        textures.creator,
        textures.icons.get(&index),
        textures.icons.get(&23_u16),
    ) else {
        return Ok(false);
    };
    let pixels = health(herald.width);
    if pixels.is_some_and(|(filled, color)| {
        filled > herald.width.saturating_sub(2_u32) || color.a != 255_u8
    }) {
        return Ok(false);
    }
    let key = Key {
        index,
        color: [player_color.r, player_color.g, player_color.b],
        health: pixels.map(|(filled, color)| (filled, [color.r, color.g, color.b])),
    };
    let cache = &mut textures.heralds;
    if cache.clock == u64::MAX {
        cache.entries.clear();
        cache.bytes = 0_usize;
        cache.clock = 0_u64;
    }
    cache.clock = cache.clock.saturating_add(1_u64);
    if !cache.entries.contains_key(&key) {
        let Some((image, top)) = compose(herald, flag, player_color, key.health)? else {
            return Ok(false);
        };
        let texture = texture_from_rgba(creator, &image)?;
        cache.reserve(image.data.len());
        cache.bytes = cache.bytes.saturating_add(image.data.len());
        // Reserve can evict another entry, so acquire the map entry only AFTER it.
        cache.entries.entry(key).or_insert(Entry {
            texture,
            top,
            size: (image.width, image.height),
            bytes: image.data.len(),
            last: cache.clock,
        });
        #[cfg(test)]
        {
            cache.uploads = cache.uploads.saturating_add(1_u64);
        }
    }
    let Some(entry) = cache.entries.get_mut(&key) else {
        return Ok(false);
    };
    entry.last = cache.clock;
    /* Same UnitActor source recipe, scaled as world annotation per requested
     * zoom policy. Keep unscaled bounded source/cache keys; zoom changes only
     * destination, not source pixels, HP thresholds or UI scale.
     */
    let (anchor,zoom)=origin;
    let destination=Rect::new(anchor.0,anchor.1.saturating_sub(entry.top.saturating_mul(i32::try_from(zoom).unwrap_or(1_i32))),entry.size.0.saturating_mul(zoom),entry.size.1.saturating_mul(zoom));
    let shared=if let Some(atlas)=atlas {
        atlas.copy(canvas,creator,super::actor_atlas::Request {key:super::actor_atlas::Key::Herald((key.index,key.color,key.health)),size:entry.size,destination,flipped:false,alpha:255_u8},|| {
            let Some((image,_top))=compose(herald,flag,player_color,key.health)? else{return Err(asset_error("Original herald source no longer fits its immutable recipe".to_owned()));};
            Ok(alloc::borrow::Cow::Owned(image.data))
        })?
    }else{false};
    if !shared {canvas.copy(&entry.texture,None,destination).map_err(runtime_error)?;}
    // Preserve source Sample::draw's terminal color, including known zero HP.
    if let Some((filled, color)) = pixels {
        canvas.set_draw_color(if filled > 0_u32 { color } else { Color::BLACK });
    }
    #[cfg(test)]
    {
        cache.copies = cache.copies.saturating_add(1_u64);
    }
    Ok(true)
}
impl Cache<'_> {
    /// Evict least-recently-used complete recipes before publishing another one.
    fn reserve(&mut self, next: usize) {
        while self.entries.len() >= LIMIT || self.bytes.saturating_add(next) > BYTE_LIMIT {
            let victim = self
                .entries
                .iter()
                .min_by_key(|entry| entry.1.last)
                .map(|(key, _)| *key);
            let Some(victim) = victim else {
                break;
            };
            if let Some(entry) = self.entries.remove(&victim) {
                self.bytes = self.bytes.saturating_sub(entry.bytes);
            }
        }
    }
}
/// Exact common native/test densities; fractional/unusual states use old painting.
const fn integer_scale(value: f32) -> bool {
    matches!(value.to_bits(),bits if bits==1.0_f32.to_bits()||bits==2.0_f32.to_bits()||bits==4.0_f32.to_bits())
}
/// Compose NONOVERLAPPING source regions; never GPU readback or alpha-flattening.
fn compose(
    herald: &RgbaImage,
    flag: &RgbaImage,
    color: Color,
    health: Option<(u32, [u8; 3_usize])>,
) -> Result<Option<(RgbaImage, i32)>, GameplayError> {
    validate(herald)?;
    validate(flag)?;
    let top = flag
        .height
        .checked_add(5_u32)
        .ok_or_else(|| asset_error("Herald flag offset overflow".to_owned()))?;
    let height = top
        .checked_add(herald.height)
        .ok_or_else(|| asset_error("Herald recipe height overflow".to_owned()))?;
    let width = herald.width.max(flag.width);
    let pitch = usize::try_from(width)
        .ok()
        .and_then(|width| width.checked_mul(4_usize))
        .ok_or_else(|| asset_error("Herald recipe width overflow".to_owned()))?;
    let length = usize::try_from(height)
        .ok()
        .and_then(|height| height.checked_mul(pitch))
        .ok_or_else(|| asset_error("Herald recipe size overflow".to_owned()))?;
    if length > BYTE_LIMIT {
        return Ok(None);
    }
    let mut image = RgbaImage {
        width,
        height,
        pitch,
        data: vec![0_u8; length],
    };
    blit(&mut image, &art::colorize_map_icon(herald, color), top)?;
    if let Some((filled, rgb)) = health {
        fill(
            &mut image,
            0_u32,
            top.saturating_sub(4_u32),
            herald.width,
            4_u32,
            [0_u8, 0_u8, 0_u8, 255_u8],
        )?;
        if filled > 0_u32 {
            fill(
                &mut image,
                1_u32,
                top.saturating_sub(3_u32),
                filled,
                2_u32,
                [rgb[0_usize], rgb[1_usize], rgb[2_usize], 255_u8],
            )?;
        }
    }
    blit(&mut image, &art::colorize_map_icon(flag, color), 0_u32)?;
    Ok(Some((
        image,
        i32::try_from(top).map_err(|error| asset_error(error.to_string()))?,
    )))
}
/// Source images retain their entire RGBA rows, including partial-alpha masks.
fn blit(target: &mut RgbaImage, source: &RgbaImage, top: u32) -> Result<(), GameplayError> {
    let count = usize::try_from(source.width)
        .ok()
        .and_then(|width| width.checked_mul(4_usize))
        .ok_or_else(|| asset_error("Herald row width overflow".to_owned()))?;
    for y in 0_u32..source.height {
        let src = offset(source, 0_u32, y)?;
        let dst = offset(target, 0_u32, top.saturating_add(y))?;
        target
            .data
            .get_mut(dst..dst.saturating_add(count))
            .ok_or_else(|| asset_error("Herald destination row truncated".to_owned()))?
            .copy_from_slice(
                source
                    .data
                    .get(src..src.saturating_add(count))
                    .ok_or_else(|| asset_error("Herald source row truncated".to_owned()))?,
            );
    }
    Ok(())
}
/// Exact opaque source HP callback pixels, disjoint from both source icon regions.
fn fill(
    image: &mut RgbaImage,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    color: [u8; 4_usize],
) -> Result<(), GameplayError> {
    for row in y..y.saturating_add(height) {
        for column in x..x.saturating_add(width) {
            let start = offset(image, column, row)?;
            image
                .data
                .get_mut(start..start.saturating_add(4_usize))
                .ok_or_else(|| asset_error("Herald HP rectangle truncated".to_owned()))?
                .copy_from_slice(&color);
        }
    }
    Ok(())
}
/// Validate whole decoded metadata, not only the first apparently usable row.
fn validate(image: &RgbaImage) -> Result<(), GameplayError> {
    let pitch = usize::try_from(image.width)
        .ok()
        .and_then(|width| width.checked_mul(4_usize))
        .ok_or_else(|| asset_error("Herald source width overflow".to_owned()))?;
    let size = usize::try_from(image.height)
        .ok()
        .and_then(|height| height.checked_mul(image.pitch))
        .ok_or_else(|| asset_error("Herald source height overflow".to_owned()))?;
    if pitch == 0_usize || image.height == 0_u32 || image.pitch < pitch || image.data.len() < size {
        return Err(asset_error(
            "Herald source dimensions/pitch/buffer are inconsistent".to_owned(),
        ));
    }
    Ok(())
}
/// Checked row/column indexing; source/recipe dimensions remain authoritative.
fn offset(image: &RgbaImage, x: u32, y: u32) -> Result<usize, GameplayError> {
    if x >= image.width || y >= image.height {
        return Err(asset_error(
            "Herald source position is outside its image".to_owned(),
        ));
    }
    usize::try_from(y)
        .ok()
        .and_then(|row| row.checked_mul(image.pitch))
        .and_then(|row| {
            usize::try_from(x)
                .ok()
                .and_then(|column| column.checked_mul(4_usize))
                .and_then(|column| row.checked_add(column))
        })
        .ok_or_else(|| asset_error("Herald pixel offset overflow".to_owned()))
}
/// Count only actual old native texture-copy boundaries, never inferred budgets.
#[cfg(test)]
pub(in crate::gameplay::runtime) const fn note(textures: &mut GameplayTextures<'_>) {
    textures.heralds.copies = textures.heralds.copies.saturating_add(1_u64);
}
/// Current actual native copy count, separate from actor body submission.
#[cfg(test)]
pub(in crate::gameplay::runtime) const fn copies(textures: &GameplayTextures<'_>) -> u64 {
    textures.heralds.copies
}
/// Successful recipe uploads for no-warm-upload and resource-bound regressions.
#[cfg(test)]
pub(in crate::gameplay::runtime) const fn uploads(textures: &GameplayTextures<'_>) -> u64 {
    textures.heralds.uploads
}

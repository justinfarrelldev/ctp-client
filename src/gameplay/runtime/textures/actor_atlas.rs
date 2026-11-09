//! Bounded native sprite/herald regions, never flattened or reordered actors.
use crate::gameplay::{GameplayError, runtime_error};
use alloc::{borrow::Cow, collections::BTreeMap, vec, vec::Vec};
use sdl2::{
    pixels::PixelFormatEnum,
    rect::Rect,
    render::{BlendMode, Canvas, RenderTarget, Texture, TextureCreator},
};
/// Checked shelf placement and edge-replicated straight RGBA, independent of SDL.
use crate::display::regions as packing;
use packing::{Placement, Shelf};

/* Released ctp2_source/ctp2_code/gfx/spritesys/UnitActor.cpp::{Draw,DrawHerald,
 * DrawHealthBar,DrawStackingIndicator} and gfx/tilesys/tileset.h::MAPICON_HERALD*
 * remain the actor/art authority. No LDL/style/position/scaling decision changes.
 * Preserve each original sprite/shadow image and herald recipe as separate RGBA
 * regions; NEVER blend overlapping translucent actors onto transparent targets
 * or reorder sprite -> herald -> selection / inter-actor painter order.
 * SDL2 release-2.26.5 src/render/opengl/SDL_render_gl.c::GL_RunCommandQueue batches
 * consecutive same-texture/blend geometry. Sharing regions removes texture
 * switches, not graphics. One replicated edge pixel preserves clamp sampling.
 * Only exact raster scales use this path; unsupported/exhausted resources retain
 * the original direct painter. Keys contain immutable visual facts, not units,
 * turns, revisions, frame timestamps, hidden health or canonical membership.
 */
/// One power-of-two page; exact integer UV edges avoid fitted/rounded source art.
const SIDE: u32 = 1024_u32;
/// Maximum consecutive source quads before alternating texture lanes. SDL2
/// `GL_RunCommandQueue` merges adjacent geometry; native AMD/RDP measurements show
/// unbounded runs slower despite fewer draws.16 quads retain exact painter order,
/// avoid unsafe flushes/dummy draws, and bound merged geometry to96 vertices.
const COPY_LIMIT: u8 = 16_u8;
/// Four RGBA pages: at most16MiB, plus bounded region metadata.
const PAGE_LIMIT: usize = 4_usize;
/// A pathological inventory of tiny images cannot grow CPU metadata indefinitely.
const REGION_LIMIT: usize = 2048_usize;
/// `SDL_render.h::SDL_RENDERER_ACCELERATED`, not a vendor/driver-name preference.
const ACCELERATED: u32 = 0x0000_0002_u32;
/// Original herald index/player mask/validated HP recipe, not world identity.
pub(in crate::gameplay::runtime) type HeraldRecipe =
    (u16, [u8; 3_usize], Option<(u32, [u8; 3_usize])>);
/// Canonical visual identity, never an actor, revision or animation timestamp.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::gameplay::runtime) enum Key {
    /// Exact installed sprite/action/stored-facing/frame image.
    Sprite((u16, usize, u8, u16)),
    /// Existing disjoint herald recipe; unknown HP differs from known zero.
    Herald(HeraldRecipe),
}
/// One original image copy with unchanged intrinsic dimensions and alpha.
#[derive(Clone, Copy)]
pub(in crate::gameplay::runtime) struct Request {
    /// Immutable installed image or known source herald recipe.
    pub(in crate::gameplay::runtime) key: Key,
    /// Original source image size, not the atlas page dimensions.
    pub(in crate::gameplay::runtime) size: (u32, u32),
    /// Exact existing painter destination, with no fitting/rescaling changes.
    pub(in crate::gameplay::runtime) destination: Rect,
    /// Original west-facing reflection, never another decoded source image.
    pub(in crate::gameplay::runtime) flipped: bool,
    /// Original sampled per-frame transparency, not flattened into the page.
    pub(in crate::gameplay::runtime) alpha: u8,
}
/// One committed image region; page padding is never part of its source bounds.
#[derive(Clone, Copy)]
struct Region {
    /// Exact intrinsic source image bounds inside this page.
    rect: Rect,
    /// Same-key incompatible source geometry must not become a stale copy.
    size: (u32, u32),
}
/// Renderer resource lane, never a visual key or canonical world identity.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Lane {
    /// Start each actor pass here so small scenes need only one page.
    #[default]
    First,
    /// Bound large consecutive-copy batches without reordering native commands.
    Second,
}
impl Lane {
    /// Alternate the two fixed resource domains, never grow a per-frame key.
    const fn other(self) -> Self {
        match self {
            Self::First => Self::Second,
            Self::Second => Self::First,
        }
    }
}
/// Regions and packing state owned by one native SDL texture.
struct Page<'texture> {
    /// One of two submission lanes, NOT an actor/frame/revision cache identity.
    lane: Lane,
    /// RGBA storage, never shared between renderer owners.
    texture: Texture<'texture>,
    /// Only completely uploaded sources are addressable.
    regions: BTreeMap<Key, Region>,
    /// Shelf state is committed only after successful upload.
    shelf: Shelf,
    /// Deterministic LRU stamp, not elapsed animation time.
    last: u64,
    /// Never evict a page already used by this painter pass.
    epoch: u64,
}
impl<'texture> Page<'texture> {
    /// Zero unused GPU storage once; all later writes are checked bounded regions.
    fn new<C>(creator: &'texture TextureCreator<C>, lane: Lane) -> Result<Self, String> {
        let mut texture = creator
            .create_texture_static(PixelFormatEnum::RGBA32, SIDE, SIDE)
            .map_err(|error| error.to_string())?;
        let pitch = usize::try_from(SIDE)
            .ok()
            .and_then(|side| side.checked_mul(4_usize))
            .ok_or("atlas pitch overflow")?;
        let length = pitch
            .checked_mul(usize::try_from(SIDE).map_err(|error| error.to_string())?)
            .ok_or("atlas size overflow")?;
        texture
            .update(None, &vec![0_u8; length], pitch)
            .map_err(|error| error.to_string())?;
        texture.set_blend_mode(BlendMode::Blend);
        Ok(Self {
            lane,
            texture,
            regions: BTreeMap::new(),
            shelf: Shelf::default(),
            last: 0_u64,
            epoch: 0_u64,
        })
    }
}
/// Planned source destination; no metadata changes before validation/publication.
#[derive(Clone, Copy)]
enum Destination {
    /// Available shelf space in an existing page.
    Fit(usize, Placement),
    /// Reuse the least-recent page not referenced by this painter pass.
    Reuse(usize, Placement),
    /// Add one page within the independent GPU budget.
    New(Placement),
}
/// Owner-local page cache; software tests use memory surfaces, not desktop windows.
#[derive(Default)]
pub(in crate::gameplay::runtime) struct Cache<'texture> {
    /// Page textures cannot escape or be shared between renderer owners.
    pages: Vec<Page<'texture>>,
    /// Current painter pass, not an actor/clock cache key.
    epoch: u64,
    /// Monotonic deterministic page-use ordering.
    clock: u64,
    /// Exceptional raster/renderer paths preserve the old painter.
    active: bool,
    /// Actual renderer capability, even when memory tests force the region path.
    accelerated: bool,
    /// Alternate bounded same-texture runs without changing graphics/order.
    lane: Lane,
    /// Successful region copies in this run, reset at each complete actor pass.
    copied: u8,
    /// Native allocation/update failure disables this optional cache once.
    unavailable: bool,
}
impl<'texture> Cache<'texture> {
    /// One actor painter pass, so a still-used page cannot be silently evicted.
    pub(in crate::gameplay::runtime) fn begin<T: RenderTarget>(&mut self, canvas: &Canvas<T>) {
        if self.epoch == u64::MAX || self.clock == u64::MAX {
            self.pages.clear();
            self.epoch = 0_u64;
            self.clock = 0_u64;
        }
        self.epoch = self.epoch.saturating_add(1_u64);
        self.lane = Lane::First;
        self.copied = 0_u8;
        let scale = canvas.scale();
        // Memory-surface test builds exercise the same region/pixel path. Native
        // software renderers retain the cheaper original copy path in production.
        let flags = canvas.info().flags;
        self.accelerated = flags & ACCELERATED != 0_u32;
        self.active = !self.unavailable && compatible(flags, scale, cfg!(test));
    }
    /// Copy a stable source region or retain the unchanged direct painter.
    pub(in crate::gameplay::runtime) fn copy<'pixels, T: RenderTarget>(
        &mut self,
        canvas: &mut Canvas<T>,
        creator: &'texture TextureCreator<T::Context>,
        request: Request,
        pixels: impl FnOnce() -> Result<Cow<'pixels, [u8]>, GameplayError>,
    ) -> Result<bool, GameplayError> {
        // SDL2 src/render/software/SDL_render_sw.c::SW_RenderCopyEx crops atlas
        // regions into an intermediate ARGB surface; whole standalone images can
        // avoid that conversion. Their blend rounding differs (real Settler
        // direction5, blue35 vs36). Keep software reflection pixel-exact through
        // the original painter, including tests; native geometry has no such crop.
        if request.flipped && !self.accelerated {
            return Ok(false);
        }
        if !self.active || !packing::fits_page(request.size, SIDE) {
            return Ok(false);
        }
        let resident = self.pages.iter().enumerate().find_map(|(index, page)| {
            if page.lane != self.lane {
                return None;
            }
            page.regions
                .get(&request.key)
                .copied()
                .map(|region| (index, region))
        });
        let (index, region) = if let Some((index, region)) = resident {
            if region.size != request.size {
                return Ok(false);
            }
            (index, region)
        } else {
            let Some(destination) = self.destination(request.size) else {
                return Ok(false);
            };
            let data = pixels()?;
            let Some(padded) = packing::pixels(request.size, &data,SIDE) else {
                return Ok(false);
            };
            let Some(placed) = self.upload(creator, destination, request, &padded) else {
                return Ok(false);
            };
            placed
        };
        self.clock = self.clock.saturating_add(1_u64);
        let Some(page) = self.pages.get_mut(index) else {
            return Ok(false);
        };
        page.last = self.clock;
        page.epoch = self.epoch;
        page.texture.set_alpha_mod(request.alpha);
        canvas
            .copy_ex(
                &page.texture,
                Some(region.rect),
                request.destination,
                0.0_f64,
                None,
                request.flipped,
                false,
            )
            .map_err(runtime_error)?;
        self.copied = self.copied.saturating_add(1_u8);
        if self.copied >= COPY_LIMIT {
            self.copied = 0_u8;
            self.lane = self.lane.other();
        }
        Ok(true)
    }
    /// Prefer free current space; otherwise reclaim only a non-current LRU page.
    fn destination(&self, size: (u32, u32)) -> Option<Destination> {
        let entries = self
            .pages
            .iter()
            .fold(0_usize, |sum, page| sum.saturating_add(page.regions.len()));
        if entries < REGION_LIMIT {
            if let Some((index, place)) = self.pages.iter().enumerate().find_map(|(index, page)| {
                if page.lane != self.lane {
                    return None;
                }
                page.shelf.place(size, SIDE).map(|place| (index, place))
            }) {
                return Some(Destination::Fit(index, place));
            }
            if self.pages.len() < PAGE_LIMIT {
                return Shelf::default().place(size, SIDE).map(Destination::New);
            }
        }
        let index = self
            .pages
            .iter()
            .enumerate()
            .filter(|entry| entry.1.epoch != self.epoch)
            .min_by_key(|entry| (entry.1.last, entry.0))
            .map(|(index, _)| index)?;
        Shelf::default()
            .place(size, SIDE)
            .map(|place| Destination::Reuse(index, place))
    }
    /// Native failure never publishes an incomplete region or retries every frame.
    fn disable(&mut self, error: &str) {
        log::debug!("Actor atlas unavailable; retaining direct painter: {error}");
        self.unavailable = true;
        self.active = false;
        self.pages.clear();
    }
    /// Upload first, then atomically publish packing and visual identity metadata.
    fn upload<C>(
        &mut self,
        creator: &'texture TextureCreator<C>,
        destination: Destination,
        request: Request,
        padded: &[u8],
    ) -> Option<(usize, Region)> {
        let (index, place, reuse) = match destination {
            Destination::Fit(index, place) => (index, place, false),
            Destination::Reuse(index, place) => (index, place, true),
            Destination::New(place) => match Page::new(creator, self.lane) {
                Ok(page) => {
                    let index = self.pages.len();
                    self.pages.push(page);
                    (index, place, false)
                }
                Err(error) => {
                    self.disable(&error);
                    return None;
                }
            },
        };
        let page = self.pages.get_mut(index)?;
        let pitch = usize::try_from(place.outer.width())
            .ok()?
            .checked_mul(4_usize)?;
        if let Err(error) = page.texture.update(Some(place.outer), padded, pitch) {
            self.disable(&error.to_string());
            return None;
        }
        if reuse {
            page.lane = self.lane;
            page.regions.clear();
        }
        page.shelf = place.after;
        let region = Region {
            rect: place.inner,
            size: request.size,
        };
        page.regions.insert(request.key, region);
        Some((index, region))
    }
    /// Actual resources, not inferred from command count or a guessed texture ID.
    #[cfg(test)]
    fn counts(&self) -> (usize, usize) {
        (
            self.pages.len(),
            self.pages
                .iter()
                .fold(0_usize, |sum, page| sum.saturating_add(page.regions.len())),
        )
    }
    /// Renderer-local resident page identity, independent of actor IDs.
    #[cfg(test)]
    fn location(&self, key: Key) -> Option<usize> {
        self.pages
            .iter()
            .position(|page| page.regions.contains_key(&key))
    }
}
impl<'texture> super::GameplayTextures<'texture> {
    /// Actual source categories sharing native pages, not inferred copy counts.
    #[cfg(test)]
    pub(in crate::gameplay::runtime) fn actor_atlas_inventory(&self) -> (usize, usize, usize) {
        let (mut sprites, mut heralds) = (0_usize, 0_usize);
        for page in &self.actor_atlas.pages {
            for key in page.regions.keys() {
                match *key {
                    Key::Sprite(_) => sprites = sprites.saturating_add(1_usize),
                    Key::Herald(_) => heralds = heralds.saturating_add(1_usize),
                }
            }
        }
        (self.actor_atlas.pages.len(), sprites, heralds)
    }
    /// Lend a distinct atlas owner so source sampling can borrow the frame cache
    /// without aliasing. Restore the cache even when the actor painter errors.
    pub(in crate::gameplay::runtime) fn with_actor_atlas<T>(
        &mut self,
        paint: impl FnOnce(
            &mut Self,
            &mut Cache<'texture>,
            Option<&'texture TextureCreator<sdl2::video::WindowContext>>,
        ) -> Result<T, GameplayError>,
    ) -> Result<T, GameplayError> {
        let creator = self.creator;
        let mut atlas = core::mem::take(&mut self.actor_atlas);
        let result = paint(self, &mut atlas, creator);
        self.actor_atlas = atlas;
        result
    }
}

/// Keep the software fallback and exceptional transform policy testable without
/// initializing a video driver, changing hints or touching a native desktop.
fn compatible(flags: u32, scale: (f32, f32), software_allowed: bool) -> bool {
    (software_allowed || flags & ACCELERATED != 0_u32) && raster(scale.0) && raster(scale.1)
}
/// Avoid unproven fractional source UV rounding; retain exact source fallback.
fn raster(value: f32) -> bool {
    [1.0_f32, 2.0_f32, 4.0_f32]
        .iter()
        .any(|candidate| candidate.to_bits() == value.to_bits())
}
/// Independent page/entry budgets, LRU, corruption and fallback admission.
#[cfg(test)]
mod resource_tests;
/// Fileless surface-only work/alpha proofs; no video init, files or environment.
#[cfg(test)]
mod tests;

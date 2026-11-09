//! Bounded native viewport submission, independent of authoritative model ownership.
use super::super::Transform;
use crate::gameplay::{GameplayError, runtime_error, runtime::Camera};
use sdl2::{
    pixels::{Color, PixelFormatEnum},
    render::{BlendMode, Canvas, Texture, TextureCreator},
    video::{Window, WindowContext},
};

/// One optional full-density ground image; larger outputs retain ordinary chunks.
const MAX_BYTES: u64 = 16_u64 * 1024_u64 * 1024_u64;

/// Exact viewport dependencies; chunk damage is supplied separately by its owner.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Key {
    /// Includes periodic domains, topology, signed translation and source zoom.
    camera: Camera,
    /// Exact native output, clipping, blending and transformation state.
    transform: Transform,
}

/// One renderer-owned completed image, never a cache of game state or animation.
#[derive(Default)]
pub(super) struct Presentation<'texture> {
    /// Only a completely successful composition can become warm.
    key: Option<Key>,
    /// Last submitted view; continuously changing cameras use direct chunks.
    observed: Option<Key>,
    /// Opaque native-density pixels, with no scaling or image conversion.
    image: Option<Texture<'texture>>,
    /// A rejected optional allocation is not retried each identical frame.
    failed: Option<(u32, u32)>,
}

/// Admission bounds are independent of map size, animation and received revisions.
fn supported(extent: (u32, u32), enabled: bool) -> bool {
    enabled && extent.0 > 0_u32 && extent.1 > 0_u32
        && u64::from(extent.0).checked_mul(u64::from(extent.1))
            .and_then(|pixels| pixels.checked_mul(4_u64)).is_some_and(|bytes| bytes <= MAX_BYTES)
}

impl<'texture> Presentation<'texture> {
    /// Source chunks can change during a scissored scene repair without using this
    /// optional full viewport. Keep their damage pending until that viewport rebuilds.
    pub(super) const fn invalidate(&mut self) {self.key=None;}
    /// Admit a candidate transactionally; preserve old storage on optional failure.
    fn prepare(&mut self, extent: (u32, u32), create: impl FnOnce() -> Result<Texture<'texture>, String>) -> bool {
        if self.image.as_ref().is_some_and(|image| {
            let size = image.query();
            (size.width, size.height) == extent
        }) { return true; }
        if self.failed == Some(extent) { return false; }
        self.key = None;
        match create() {
            Ok(mut image) => {
                image.set_blend_mode(BlendMode::None);
                self.image = Some(image);
                self.failed = None;
                true
            }
            Err(error) => {
                log::debug!("Optional retained ground submission unavailable: {error}");
                self.failed = Some(extent);
                false
            }
        }
    }

    /* Released ctp2_source/ctp2_code/gfx/tilesys/tiledmap.cpp::TiledMap::
     * RepaintTiles/Refresh retain m_mapSurface; UpdateMixFromMap copies completed
     * ground into the mixed scene before sprites. This client already retains
     * exact world-aligned chunks, but formerly resubmitted each chunk every warm
     * frame. Compose those SAME opaque native pixels once, then submit one image.
     * Actual visible chunk damage repaints before use. A changing camera or
     * transform retains direct chunk submission, avoiding an extra full target
     * repaint each scrolling frame; a newly stable view composes once. Actors,
     * shadows, captions, highlights and HUD stay in their existing order.
     * No map LDL control or new style/geometry exists: civ3.ldl tile resources and
     * controlpanel.ldl HUD remain unchanged. The16MiB optional pixel budget is a
     * modern resource bound, not retail scaling. Larger/unsupported/software
     * outputs and failed optional allocations keep the existing chunk path.
     * This is not window-backbuffer retention or a claim that Present is free.
     */
    /// Returns false only when the caller must submit its ordinary native chunks.
    #[expect(clippy::too_many_arguments, reason = "Independent native renderer, creator, camera, transform, damage and painter owners")]
    pub(super) fn draw(
        &mut self,
        canvas: &mut Canvas<Window>,
        creator: &'texture TextureCreator<WindowContext>,
        camera: &Camera,
        transform: Transform,
        damaged: bool,
        enabled: bool,
        paint: impl FnOnce(&mut Canvas<Window>) -> Result<(), GameplayError>,
    ) -> Result<bool, GameplayError> {
        if !supported(transform.extent, enabled) || !transform.native_copy() { return Ok(false); }
        let key = Key { camera: *camera, transform };
        let changing = self.observed.is_some_and(|previous| previous != key);
        self.observed = Some(key);
        if changing {
            self.key = None;
            return Ok(false);
        }
        let extent = transform.extent;
        if !self.prepare(extent, || creator.create_texture_target(PixelFormatEnum::RGBA8888, extent.0, extent.1)
            .map_err(|error| error.to_string())) { return Ok(false); }
        let Some(image) = self.image.as_mut() else { return Ok(false); };
        if damaged || self.key != Some(key) {
            self.key = None;
            let color = canvas.draw_color();
            let mut painted = Ok(());
            let switched = canvas.with_texture_canvas(image, |target| {
                painted = target.set_scale(1.0_f32, 1.0_f32).map_err(runtime_error).and_then(|()| {
                    target.set_viewport(None);
                    target.set_clip_rect(None);
                    target.set_blend_mode(transform.blend);
                    target.set_draw_color(Color::RGB(0_u8, 0_u8, 0_u8));
                    target.clear();
                    paint(target)
                });
            }).map_err(|error| runtime_error(error.to_string()));
            let restored = transform.apply(canvas);
            canvas.set_draw_color(color);
            switched.and(painted).and(restored)?;
            self.key = Some(key);
        }
        canvas.copy(image, None, None).map_err(runtime_error)?;
        Ok(true)
    }
}

/// Fileless pixel, admission, allocation-failure and interrupted-paint checks.
#[cfg(test)]
mod tests;

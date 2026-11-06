//! Session-owned vector-font rasters at multiple output densities.
use core::ops::Deref;
use std::path::Path;
use sdl2::ttf::{Font as NativeFont, FontStyle, Hinting, Sdl2TtfContext};

/// Keeps source-point metrics independent of output-pixel raster density.
pub(in crate::gameplay::runtime) struct Font<'ttf, 'rwops> {
    /// Source-size font is always used for layout and hit geometry.
    native: NativeFont<'ttf, 'rwops>,
    /// Bounded higher-density faces, loaded once, never per text/frame.
    dense: Vec<(u32, NativeFont<'ttf, 'rwops>)>,
    /// Unique weakly observable lifetime/style identity for retained UI pixels.
    epoch:super::retention::Epoch,
}
impl<'ttf> Font<'ttf, 'static> {
    /// Loads the same authorized face at each supported density without copying files.
    pub(in crate::gameplay::runtime) fn load(context: &'ttf Sdl2TtfContext, path: &Path, size: u16) -> Result<Self, String> {
        let native = context.load_font(path, size)?;
        let mut dense = Vec::new();
        for density in [2_u16, 4_u16, 8_u16] {
            let pixels = size.checked_mul(density).ok_or_else(|| "font density exceeds SDL point-size limit".to_owned())?;
            dense.push((u32::from(density), context.load_font(path, pixels)?));
        }
        Ok(Self { native, dense,epoch:super::retention::Epoch::default() })
    }
}
impl Font<'_, '_> {
    /// Applies source flags consistently, including future high-density painting.
    pub(in crate::gameplay::runtime) fn set_style(&mut self, style: FontStyle) {
        self.epoch=super::retention::Epoch::default();
        self.native.set_style(style);
        for entry in &mut self.dense { entry.1.set_style(style); }
    }
    /// Retains the existing hinting policy at every raster size.
    pub(in crate::gameplay::runtime) fn set_hinting(&mut self, hinting: &Hinting) {
        self.epoch=super::retention::Epoch::default();
        self.native.set_hinting(hinting.clone());
        for entry in &mut self.dense { entry.1.set_hinting(hinting.clone()); }
    }
    /* Released ctp2_source/ctp2_code/ui/aui_common/aui_textbase.cpp::
     * TextReloadFont selects LDL face/size/style; aui_bitmapfont.cpp::DrawString
     * paints that text into the original screen. Installed ctp_template.ldl::
     * CTP2_STANDARD_FONT and civ3.ldl::TiledMapFontStringTable still establish
     * our logical sizes. Output-density faces are a client rendering correction,
     * NOT larger controls or altered source metrics. Rasterize above 1x from
     * the same vector font rather than magnifying source-size glyph pixels.
     * Powers of two bound session resources; intermediate densities downsample.
     */
    /// Returns actual immutable raster face and its pixels-per-source-pixel ratio.
    pub(in crate::gameplay::runtime) fn raster(&self, requested: f32) -> (&NativeFont<'_, '_>, u32) {
        if requested <= 1.0_f32 { return (&self.native, 1_u32); }
        for entry in &self.dense {
            if f64::from(entry.0) >= f64::from(requested) { return (&entry.1, entry.0); }
        }
        self.dense.last().map_or((&self.native, 1_u32), |entry| (&entry.1, entry.0))
    }
    /// Safe resource/mutation identity; never dereference or reuse a native address.
    pub(in crate::gameplay::runtime) fn retention_stamp(&self)->super::retention::Stamp {self.epoch.stamp()}
    /// All live native identities admitted by the existing typed raster memo.
    pub(in crate::gameplay::runtime) fn raster_keys(&self) -> impl Iterator<Item = usize> + '_ {
        core::iter::once(core::ptr::from_ref(&self.native).addr()).chain(self.dense.iter().map(|entry| core::ptr::from_ref(&entry.1).addr()))
    }
}
impl<'ttf, 'rwops> Deref for Font<'ttf, 'rwops> {
    type Target = NativeFont<'ttf, 'rwops>;
    fn deref(&self) -> &Self::Target { &self.native }
}

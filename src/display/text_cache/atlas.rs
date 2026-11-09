//! Optional exact text regions; native ownership remains on the creating thread.
/// Memory-only transactional native failure regression.
#[cfg(test)]
mod tests;
use super::{Metadata,NativeTexture};
use crate::display::regions::{self,Shelf};
use alloc::rc::Rc;
use core::cell::Cell;
use sdl2::{pixels::{Color,PixelFormatEnum},rect::Rect,render::{BlendMode,TextureCreator},surface::SurfaceRef,video::WindowContext};
/// One bounded page, not a per-label or per-frame allocation.
pub(super) const SIDE:u32=1024_u32;
/// Charged against the EXISTING aggregate retained native byte budget.
pub(super) const BYTES:usize=4_usize*1024_usize*1024_usize;
/// One resource owner and transactional shelf; old regions never move or overlap.
pub(super) struct Page {
    /// Strong creator-owned native storage, shared only inside this renderer session.
    texture:Rc<NativeTexture>,
    /// Changes only after a complete validated source upload.
    shelf:Cell<Shelf>,
}
impl Page {
    /// Immutable creator-owned storage for exact synchronous region copies.
    pub(super) const fn native(&self)->&Rc<NativeTexture> {&self.texture}
    /// Native allocation errors disable only optional packing, not ordinary text.
    pub(super) fn new(creator:Rc<TextureCreator<WindowContext>>)->Result<Self,String> {Ok(Self {texture:Rc::new(NativeTexture::page(creator,SIDE)?),shelf:Cell::new(Shelf::default())})}
    /// Restart only when NO entry/copy can still refer to any old page region.
    pub(super) fn empty(&self) {self.shelf.set(Shelf::default());}
    /// Every nonordinary conversion/modulation case keeps SDL's direct upload path.
    pub(super) fn compatible(metadata:&Metadata)->bool {
        metadata.format.byte_size_per_pixel()==4_usize&&metadata.color==Color::RGB(255_u8,255_u8,255_u8)&&metadata.alpha==255_u8&&metadata.blend==BlendMode::Blend&&metadata.key.is_none()&&regions::fits_page((metadata.width,metadata.height),SIDE)
    }
    /* Released ctp2_source/ctp2_code/ui/aui_common/aui_bitmapfont.cpp::
     * aui_BitmapFont::{Load,DrawString}, aui_textbase.cpp::DrawThisText and
     * aui_hypertextbase.cpp::AddHyperStatics retain original source text runs.
     * Installed english/uidata/layouts/{ctp_template,editqueue,science,
     * greatlibrary,controlpanel}.ldl keep every face/point/style/position/color.
     * This SDL resource optimization packs COMPLETE unchanged raster results,
     * never guessed glyphs, recomputed advances, reordered labels or alpha
     * flattened against another source. Exact same edge replication as actor
     * storage preserves clamp sampling at fractional output densities. Surface
     * keys/modulation/unsupported conversions remain the original direct path.
     */
    /// Convert all four channels exactly, including original transparent edge RGB.
    pub(super) fn insert(&self,surface:&SurfaceRef,metadata:&Metadata)->Result<Option<Rect>,String> {self.insert_with(surface,metadata,|rect,pixels,pitch|self.texture.update(rect,pixels,pitch))}
    /// Inject native publication errors without files, real input or a broken driver.
    fn insert_with(&self,surface:&SurfaceRef,metadata:&Metadata,upload:impl FnOnce(Rect,&[u8],usize)->Result<(),String>)->Result<Option<Rect>,String> {
        let size=(metadata.width,metadata.height);let Some(placed)=self.shelf.get().place(size,SIDE) else{return Ok(None);};
        let converted=surface.convert_format(PixelFormatEnum::RGBA32)?;
        let Some(bytes)=converted.without_lock() else{return Ok(None);};
        let pitch=usize::try_from(converted.pitch()).map_err(|error|error.to_string())?;
        let width=usize::try_from(size.0).map_err(|error|error.to_string())?.checked_mul(4_usize).ok_or("text row size overflow")?;
        let height=usize::try_from(size.1).map_err(|error|error.to_string())?;
        if pitch<width||pitch==0_usize {return Ok(None);}
        let mut tight=Vec::with_capacity(width.checked_mul(height).ok_or("text source size overflow")?);
        for row in bytes.chunks_exact(pitch).take(height) {let Some(row)=row.get(..width) else{return Ok(None);};tight.extend_from_slice(row);}
        let Some(padded)=regions::pixels(size,&tight,SIDE) else{return Ok(None);};
        let upload_pitch=usize::try_from(placed.outer.width()).map_err(|error|error.to_string())?.checked_mul(4_usize).ok_or("text padded row overflow")?;
        upload(placed.outer,&padded,upload_pitch)?;self.shelf.set(placed.after);Ok(Some(placed.inner))
    }
}

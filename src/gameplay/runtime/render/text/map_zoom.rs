//! Zoom only world captions; native control fonts and global UI scale stay unchanged.
use super::{draw_bitmap_scaled,draw_centered_text,raster_memo};
use crate::gameplay::{GameplayError,runtime_error,runtime::fonts::Font};
use sdl2::{pixels::Color,rect::Rect,render::Canvas,video::Window};

/* Released ctp2_source/ctp2_code/gfx/tilesys/tiledraw.cpp::TiledMap::DrawCityNames
 * owns map caption/population strips; original civ3.ldl TiledMapFontStringTable
 * selects their font, not a manager/LDL control scale. The requested extension
 * zooms the complete source caption with the terrain. Preserve source metrics,
 * colors/strings and current overlay UI scale; request available native-density
 * glyphs for this world destination rather than enlarge a whole UI framebuffer.
 */
/// Center the same source metrics in a world-scaled caption rectangle.
pub(in crate::gameplay::runtime::render) fn centered(canvas:&mut Canvas<Window>,font:Option<&Font<'_,'_>>,text:&str,rect:Rect,color:Color,zoom:u32)->Result<(),GameplayError> {
    if zoom==1_u32 {return draw_centered_text(canvas,font,text,rect,color,false);}
    if text.is_empty() {return Ok(());}
    let size=font.and_then(|font|font.size_of(text).ok()).unwrap_or_else(||(u32::try_from(text.len()).unwrap_or(0_u32).saturating_mul(6_u32),7_u32));
    let x=rect.x().saturating_add(i32::try_from(rect.width().checked_div(zoom).unwrap_or(0_u32).saturating_sub(size.0).div_euclid(2_u32).saturating_mul(zoom)).unwrap_or(0_i32));
    let y=rect.y().saturating_add(i32::try_from(rect.height().checked_div(zoom).unwrap_or(0_u32).saturating_sub(size.1).div_euclid(2_u32).saturating_mul(zoom)).unwrap_or(0_i32));
    at(canvas,font,text,(x,y),color,zoom)
}

/// Paint at the unchanged source top-left scaled offset, not a control alignment.
#[expect(clippy::float_arithmetic,reason="Native glyph raster density follows existing SDL scale multiplied by integer world zoom")]
pub(in crate::gameplay::runtime::render) fn at(canvas:&mut Canvas<Window>,font:Option<&Font<'_,'_>>,text:&str,origin:(i32,i32),color:Color,zoom:u32)->Result<(),GameplayError> {
    if zoom==1_u32 {return super::draw_text(canvas,font,text,origin.0,origin.1,color);}
    if text.is_empty() {return Ok(());}
    let (x,y)=origin;
    let Some(font)=font else {return draw_bitmap_scaled(canvas,text,x,y,color,zoom);};
    let size=font.size_of(text).map_err(|error|runtime_error(error.to_string()))?;
    let width=size.0.saturating_mul(zoom);let height=size.1.saturating_mul(zoom);
    let factor=f32::from(u16::try_from(zoom).unwrap_or(1_u16));
    let scale=canvas.scale();let (raster,_density)=font.raster(scale.0.max(scale.1)*factor);
    raster_memo::with_surface(raster,text,color,None,||raster.render(text).blended(color).map_err(|error|runtime_error(error.to_string())),|surface| {
        crate::display::text_cache::copy(canvas,surface,Rect::new(x,y,width,height),false).map_err(runtime_error)
    })
}

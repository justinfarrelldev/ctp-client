//! Rasterize native UI before one scaled copy, avoiding fractional quad seams.
use super::textures::GameplayTextures;
use crate::gameplay::{display,GameplayError,runtime_error};
use sdl2::{pixels::Color,rect::Rect,render::Canvas,video::Window};

/* Released ctp2_source/ctp2_code/ui/aui_ctp2/pattern.cpp::Pattern::Draw
 * tiles source pixels; C3slider.cpp::C3Slider::DrawThis draws groove/ticks/thumb
 * from graphics.ldl/sound.ldl. controlpanel.ldl's adjacent panel/art pieces
 * share native integer edges. Our NEW UI scaling must not independently round
 * these pieces: SDL's fractional per-quad scaling left background seams.
 * Paint the same source UI at1x into a transparent UI-only surface, then copy
 * once. No terrain/units/map labels are sampled or scaled. The1x path remains
 * direct and pixel-identical. Cache one surface, reallocating only on reflow;
 * at0.25x its dimensions are4x the window (16x pixels), an explicit memory cost.
 */
/// Paints one overlay and restores renderer state even on a failed paint.
pub(super) fn draw<'texture>(canvas:&mut Canvas<Window>,textures:&mut GameplayTextures<'texture>,paint:impl FnOnce(&mut Canvas<Window>,&mut GameplayTextures<'texture>)->Result<(),GameplayError>)->Result<(),GameplayError> {
    if display::scale().percent()==100_u16 {return paint(canvas,textures);}
    let extent=display::size();let mut layer=textures.take_ui_layer(extent)?;
    let previous=canvas.scale();let viewport=canvas.viewport();let clip=canvas.clip_rect();
    let mut result=Ok(());
    let switched=canvas.with_texture_canvas(&mut layer,|target| {
        target.set_viewport(None);target.set_clip_rect(None);
        result=target.set_scale(1.0_f32,1.0_f32).map_err(runtime_error).and_then(|()| {
            target.set_draw_color(Color::RGBA(0_u8,0_u8,0_u8,0_u8));target.clear();paint(target,textures)
        });
    }).map_err(|error|runtime_error(error.to_string()));
    canvas.set_viewport(viewport);canvas.set_clip_rect(clip);
    let restored=canvas.set_scale(previous.0,previous.1).map_err(runtime_error);
    let (width,height)=display::pixel_point(i32::try_from(extent.0).unwrap_or(i32::MAX),i32::try_from(extent.1).unwrap_or(i32::MAX));
    let composed=switched.and(result).and(restored).and_then(|()|canvas.copy(&layer,None,Rect::new(0_i32,0_i32,u32::try_from(width).unwrap_or(1_u32),u32::try_from(height).unwrap_or(1_u32))).map_err(runtime_error));
    textures.retain_ui_layer(layer);composed
}

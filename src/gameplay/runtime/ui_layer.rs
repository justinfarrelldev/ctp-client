//! Rasterize UI at an integer output density before one seamless fitted copy.
use super::textures::GameplayTextures;
use crate::gameplay::{display,GameplayError,runtime_error};
use sdl2::{pixels::Color,rect::Rect,render::Canvas,video::Window};

/* Released ctp2_source/ctp2_code/ui/aui_ctp2/pattern.cpp::Pattern::Draw
 * tiles source pixels; C3slider.cpp::C3Slider::DrawThis draws groove/ticks/thumb
 * from graphics.ldl/sound.ldl. controlpanel.ldl's adjacent panel/art pieces
 * share native integer edges. Our NEW UI scaling must not independently round
 * these pieces: SDL's fractional per-quad scaling left background seams.
 * Previously this surface was always 1x, magnifying low-resolution text when
 * UI scale exceeded 100%. Use an INTEGER raster density at least as large as
 * the UI multiplier times drawable DPI, then copy once. Integer art edges
 * retain the seam fix; fonts independently rasterize at that density. Logical
 * controls, hit tests and the unchanged main menu keep their existing sizes.
 * No terrain/units/map labels are sampled. At 0.25x the existing 16x-window
 * allocation remains; at enlarged scales the target follows output density.
 */
/// Integer-density target preserves shared art edges and resolves enlarged glyphs.
#[expect(clippy::float_arithmetic, reason = "SDL output scale times the user UI multiplier selects an integer raster density")]
pub(super) fn raster_extent(extent:(u32,u32),scale:(f32,f32),percent:u16)->Result<((u32,u32),f32),GameplayError> {
    let requested=scale.0.max(scale.1)*f32::from(percent)/100.0_f32;
    let density=if requested<=1.0_f32 {1_u16} else if requested<=2.0_f32 {2_u16} else if requested<=4.0_f32 {4_u16} else {8_u16};
    let multiply=|size:u32|size.checked_mul(u32::from(density)).ok_or_else(||runtime_error("UI raster dimensions overflow".to_owned()));
    Ok(((multiply(extent.0)?,multiply(extent.1)?),f32::from(density)))
}

/// Exact-density copies keep native pixels; fractional copies filter glyph coverage.
#[expect(clippy::float_arithmetic, reason = "Compare SDL output/UI scale with integer raster density without lossy integer casts")]
pub(super) fn needs_filter(scale:(f32,f32),percent:u16,density:f32)->bool {
    let native=(density*100.0_f32).to_bits();
    (scale.0*f32::from(percent)).to_bits()!=native || (scale.1*f32::from(percent)).to_bits()!=native
}

/// Retained entry point; unchanged native pixels bypass the painter.
pub(super) fn draw_cached<'texture>(canvas:&mut Canvas<Window>,textures:&mut GameplayTextures<'texture>,warm:bool,sparse:bool,paint:impl FnOnce(&mut Canvas<Window>,&mut GameplayTextures<'texture>)->Result<(),GameplayError>)->Result<(),GameplayError> {draw_impl(canvas,textures,warm,true,sparse,paint)}

/// Paints one overlay and restores renderer state even on a failed paint.
pub(super) fn draw<'texture>(canvas:&mut Canvas<Window>,textures:&mut GameplayTextures<'texture>,paint:impl FnOnce(&mut Canvas<Window>,&mut GameplayTextures<'texture>)->Result<(),GameplayError>)->Result<(),GameplayError> {
    draw_impl(canvas,textures,false,false,false,paint)
}

/// Retains the original target/composite transform; only skip its unchanged paint.
fn draw_impl<'texture>(canvas:&mut Canvas<Window>,textures:&mut GameplayTextures<'texture>,warm:bool,force_target:bool,sparse:bool,paint:impl FnOnce(&mut Canvas<Window>,&mut GameplayTextures<'texture>)->Result<(),GameplayError>)->Result<(),GameplayError> {
    if !force_target && display::scale().percent()==100_u16 {return paint(canvas,textures);}
    let extent=display::size();
    let previous=canvas.scale();let viewport=canvas.viewport();let clip=canvas.clip_rect();
    let (raster_extent,density)=raster_extent(extent,previous,display::scale().percent())?;
    let mut layer=textures.take_ui_layer(raster_extent)?;
    let mut result=Ok(());
    let switched=if warm {Ok(())} else {canvas.with_texture_canvas(&mut layer,|target| {
        target.set_viewport(None);target.set_clip_rect(None);
        result=target.set_scale(density,density).map_err(runtime_error).and_then(|()| {
            target.set_draw_color(Color::RGBA(0_u8,0_u8,0_u8,0_u8));target.clear();paint(target,textures)
        });
    }).map_err(|error|runtime_error(error.to_string()))};
    let restored=canvas.set_scale(previous.0,previous.1).map_err(runtime_error);
    canvas.set_viewport(viewport);canvas.set_clip_rect(clip);
    let (width,height)=display::pixel_point(i32::try_from(extent.0).unwrap_or(i32::MAX),i32::try_from(extent.1).unwrap_or(i32::MAX));
    /* Released ui/aui_common/aui_textbase.cpp::DrawThisText and
     * aui_bitmapfont.cpp::DrawString paint source-font coverage; installed
     * English ctp_template.ldl::CTP2_STANDARD_FONT/controlpanel.ldl::MainMenu
     * and editqueue.ldl::EditQueue define faces/controls, not nearest-neighbor
     * magnification. This user-requested quality correction filters the FINAL
     * fractional UI composite, where nearest sampling still discarded smooth
     * dense glyph coverage at 175%. Integer rasterization above keeps adjacent
     * art edges seamless; antialiasing an OUTER edge is not an internal gap.
     * Reset sampling on cached targets for exact-density copies. No font size,
     * geometry/input, map sampling, preferences or main-menu changes.
     */
    let composed=switched.and(result).and(restored).and_then(|()| {
        super::frame::texture_sampling(&layer,needs_filter(previous,display::scale().percent(),density))?;
        copy_layer(canvas,&layer,Rect::new(0_i32,0_i32,u32::try_from(width).unwrap_or(1_u32),u32::try_from(height).unwrap_or(1_u32)),sparse)
    });
    textures.retain_ui_layer(layer);composed
}
/// Same whole-source UV transform; omit only proven empty central HUD fragments.
fn copy_layer(canvas:&mut Canvas<Window>,layer:&sdl2::render::Texture<'_>,destination:Rect,sparse:bool)->Result<(),GameplayError> {
    if !sparse {return canvas.copy(layer,None,destination).map_err(runtime_error);}
    let clip=canvas.clip_rect();let result=(||{for band in copy_bands(destination) {let Some(region)=clip.map_or(Some(band),|old|old.intersection(band)) else{continue;};canvas.set_clip_rect(region);canvas.copy(layer,None,destination).map_err(runtime_error)?;}Ok(())})();canvas.set_clip_rect(clip);result
}
/// Native-coordinate bands derived from original top-menu and radar/panel bounds.
fn copy_bands(destination:Rect)->[Rect;2_usize] {
    /* ctp2_source/ctp2_code/ui/interface/controlpanelwindow.cpp::
     * ControlPanelWindow::AdjustToScreen, radarwindow.cpp::radarwindow_Initialize
     * and ui/aui_ctp2/ctp2_menubar.cpp::ctp2_MenuBar::{AddChild,DrawThis};
     * ctp2/ctp2_data/english/uidata/layouts/controlpanel.ldl::{MENU_BUTTON,
     * MainMenu,ControlPanelWindow,RadarWindow}. Preserve existing draw_top_menu's
     *24px/layout::radar_rect's240px/184px panel bounds, NOT new scaling. Caller
     * excludes other windows/stacks/pending; scissor the SAME full-source quad
     * with2px filter margin; never rebase UVs/round separate quads/lower resolution.
     * This keeps exact fractional edge samples while avoiding transparent
     * middle-screen alpha fragments. Other states retain the whole-frame copy.
     */
    let top=display::pixel_point(0_i32,i32::try_from(crate::gameplay::ui_model::MENU_BAR_HEIGHT).unwrap_or(24_i32)).1.saturating_add(2_i32).max(0_i32);let bottom=display::pixel_point(0_i32,super::layout::radar_rect().y()).1.saturating_sub(2_i32).max(top);
    let top=u32::try_from(top).unwrap_or_else(|_|destination.height()).min(destination.height());let bottom=u32::try_from(bottom).unwrap_or_else(|_|destination.height()).min(destination.height());
    [Rect::new(destination.x(),destination.y(),destination.width(),top),Rect::new(destination.x(),destination.y().saturating_add(i32::try_from(bottom).unwrap_or(i32::MAX)),destination.width(),destination.height().saturating_sub(bottom))]
}
/// Culling work/physical-edge regressions without filesystem/window effects.
#[cfg(test)]
mod culling_tests;

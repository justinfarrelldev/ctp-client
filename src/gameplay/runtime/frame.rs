//! Render a full-window gameplay surface with native-sized LDL controls.
//!
//! Scaling each SDL draw independently drops thin glyph strokes and causes
//! one-pixel gaps at fractional high-DPI output sizes. A reusable drawable-sized
//! target keeps terrain, text, reticles, chrome and hit coordinates in agreement;
//! window points remain layout coordinates, never the backing pixel resolution.

use super::{
    Camera, MovementInputState, configure_gameplay_canvas,configure_gameplay_canvas_extent, render, textures::GameplayTextures,
};
use crate::gameplay::model::GameState;
use crate::gameplay::ui_model::InGameUiModel;
use crate::gameplay::{GameplayError, runtime_error};
use sdl2::pixels::Color;
use sdl2::render::{Canvas, Texture, TextureCreator};
use sdl2::video::{Window, WindowContext};

/// Physical drawable target, retaining the minimum-size downsampling fallback.
fn target_extent(canvas:&Canvas<Window>)->Result<(u32,u32),GameplayError> {
    let output=canvas.output_size().map_err(runtime_error)?;
    let logical=crate::gameplay::display::map_size();
    Ok((output.0.max(logical.0),output.1.max(logical.1)))
}
/// Whether native window pixels already match the complete logical map exactly.
fn direct_output(output:(u32,u32),logical:(u32,u32))->bool {output==logical && output.0>0_u32 && output.1>0_u32}

#[cfg(test)]
mod tests;
/// Installed-art whole-scene damage/fallback/picking/terminal-state regressions.
#[cfg(test)]
mod scene_tests;

/// Creates a real drawable-pixel target, not a magnified window-point raster.
pub(super) fn new_target<'texture>(creator:&'texture TextureCreator<WindowContext>,canvas:&Canvas<Window>) -> Result<Texture<'texture>,GameplayError> {
    let extent=target_extent(canvas)?;
    creator.create_texture_target(None,extent.0,extent.1).map_err(|error|runtime_error(error.to_string()))
}
/// Reallocates on drawable/window resize, including DPI-only changes; otherwise reuses it.
pub(super) fn refresh_target<'texture>(creator:&'texture TextureCreator<WindowContext>,frame:&mut Texture<'texture>,canvas:&Canvas<Window>) -> Result<(),GameplayError> {
    let extent=target_extent(canvas)?; let current=frame.query();
    if (current.width,current.height)!=extent { *frame=new_target(creator,canvas)?; }
    Ok(())
}

/// Composes one full-window frame and uploads it without presenting or file writes.
#[expect(
    clippy::too_many_arguments,
    reason = "Independent borrowed native rendering owners"
)]
pub(super) fn draw_scaled_frame<'draw, 'ttf: 'draw, 'rwops: 'draw>(
    canvas: &mut Canvas<Window>,
    frame: &mut Texture<'_>,
    textures: &mut GameplayTextures<'_>,
    state: &GameState,
    ui: &InGameUiModel,
    camera: &Camera,
    input: &MovementInputState,
    font: impl Into<super::fonts::RenderFonts<'draw, 'ttf, 'rwops>>,
) -> Result<(), GameplayError> {
    draw_presented(canvas,frame,textures,state,ui,camera,input,font).map(|_targets|())
}

/* Released ctp2_source/ctp2_code/gfx/spritesys/UnitActor.cpp::Draw and
 * ui/aui_ctp2/SelItemClick.cpp::SelectedItem::GetClickedThing share displayed
 * actors; modern SDL drawable/minimum-size fallback transforms remain exactly
 * the existing ones below. Carry the actual logical-space masks/bounds through
 * BOTH output paths, never rebuild from a later clock/canonical endpoint. No
 * LDL/control/font/art/scaling change or additional gameplay authorization.
 */
/// Native/fallback output preserves the exact successful actor descriptors for picking.
#[expect(clippy::too_many_arguments,clippy::float_arithmetic,reason="Independent borrowed render owners; SDL transforms require drawable ratios")]
pub(super) fn draw_presented<'draw,'ttf:'draw,'rwops:'draw>(canvas:&mut Canvas<Window>,frame:&mut Texture<'_>,textures:&mut GameplayTextures<'_>,state:&GameState,ui:&InGameUiModel,camera:&Camera,input:&MovementInputState,font:impl Into<super::fonts::RenderFonts<'draw,'ttf,'rwops>>)->Result<Vec<super::actor_hits::ActorHit>,GameplayError> {
    let font = font.into();
    /* Released TiledMap/aui_UI paint the screen surface directly. At exact1:1
     * native output, a second full-size FBO/final blit contributes no pixels or
     * filtering: avoid it rather than lowering resolution. Keep the existing
     * native-density target for DPI/fractional/minimum-size cases; do not change
     * source LDL geometry, source fonts, UI scale, clip or input coordinates.
     */
    let output=canvas.output_size().map_err(runtime_error)?;
    if direct_output(output,crate::gameplay::display::map_size()) {
        configure_gameplay_canvas_extent(canvas,output)?;
        return render::paint_frame(canvas,textures,state,ui,camera,input,font);
    }
    let mut result = Ok(Vec::new());
    let logical=crate::gameplay::display::map_size();
    let raster=frame.query();
    let ratio=|pixels:u32,points:u32|->Result<f32,GameplayError> {
        Ok(f32::from(u16::try_from(pixels).map_err(|error|runtime_error(error.to_string()))?)/f32::from(u16::try_from(points).map_err(|error|runtime_error(error.to_string()))?))
    };
    let scale=(ratio(raster.width,logical.0)?,ratio(raster.height,logical.1)?);
    /* Released ui/aui_common/aui_ui.cpp::aui_UI/CreateScreen and gfx/tilesys/tiledmap.cpp::
     * TiledMap paint into the screen surface; controlpanel.ldl::MainMenu and
     * ControlPanelWindow.ControlPanel.ControlTabPanel.UnitTab.TabPanel establish logical controls, not a low-DPI framebuffer limit.
     * SDL window points can be half the drawable pixels on modern displays.
     * Preserve existing geometry/input and UI scale, but rasterize the whole
     * gameplay surface at drawable density. Vector text selects dense faces;
     * original bitmap terrain/art necessarily retain their source detail.
     */
    canvas
        .with_texture_canvas(frame, |target| {
            result = configure_gameplay_canvas(target).and_then(|()| {
                target.set_scale(scale.0,scale.1).map_err(runtime_error)?;
                render::paint_frame(target, textures, state, ui, camera, input, font)
            });
        })
        .map_err(|error| runtime_error(error.to_string()))?;
    let targets=result?;
    configure_gameplay_canvas(canvas)?;
    canvas.set_draw_color(Color::RGB(0, 0, 0));
    canvas.clear();
    linear_sampling(frame)?;
    let destination = super::viewport::destination(canvas)?;
    canvas.copy(frame,None,destination).map_err(runtime_error)?;
    Ok(targets)
}

/// Production inspection is shared with the retained scene rather than sampled twice.
#[expect(clippy::too_many_arguments,reason="Independent borrowed renderer owners plus the already captured exact desired-frame proof")]
pub(super) fn draw_inspected<'draw,'ttf:'draw,'rwops:'draw>(canvas:&mut Canvas<Window>,frame:&mut Texture<'_>,textures:&mut GameplayTextures<'_>,state:&GameState,ui:&InGameUiModel,camera:&Camera,input:&MovementInputState,font:impl Into<super::fonts::RenderFonts<'draw,'ttf,'rwops>>,proof:(&super::demand::Inspection,&crate::display::demand::Demand<super::demand::Key>))->Result<Vec<super::actor_hits::ActorHit>,GameplayError> {
    let fonts=font.into();let output=canvas.output_size().map_err(runtime_error)?;
    if !direct_output(output,crate::gameplay::display::map_size()) {return draw_presented(canvas,frame,textures,state,ui,camera,input,fonts);}
    configure_gameplay_canvas_extent(canvas,output)?;
    let request=proof.0.scene_request(proof.1,textures,fonts)?;
    super::textures::retained::scene::draw(canvas,textures,request,fonts.retention_key(),|canvas,textures|render::paint_frame(canvas,textures,state,ui,camera,input,fonts))
}

/// Downsamples dense vector glyphs/overlay targets without nearest-neighbor steps.
pub(super) fn linear_sampling(texture:&Texture<'_>)->Result<(),GameplayError> {
    texture_sampling(texture,true)
}

/// Sets explicit per-texture sampling, including resetting cached native copies.
pub(super) fn texture_sampling(texture:&Texture<'_>,linear:bool)->Result<(),GameplayError> {
    let mode=if linear {sdl2::sys::SDL_ScaleMode::SDL_ScaleModeLinear} else {sdl2::sys::SDL_ScaleMode::SDL_ScaleModeNearest};
    // SAFETY: The borrowed texture is live on this renderer's owning thread.
    // SDL retains no Rust pointer. rust-sdl2 0.37 lacks this SDL 2.0.12 wrapper.
    let status=unsafe {sdl2::sys::SDL_SetTextureScaleMode(texture.raw(),mode)};
    if status==0_i32 {Ok(())} else {Err(runtime_error(sdl2::get_error()))}
}

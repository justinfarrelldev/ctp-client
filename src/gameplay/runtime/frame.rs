//! Render a full-window gameplay surface with native-sized LDL controls.
//!
//! Scaling each SDL draw independently drops thin glyph strokes and causes
//! one-pixel gaps at fractional high-DPI output sizes. A reusable logical-window
//! target keeps terrain, text, reticles, chrome and hit coordinates in agreement;
//! it is no longer a fixed800x600 image enlarged on widescreen displays.

use super::{
    Camera, MovementInputState, configure_gameplay_canvas, render, textures::GameplayTextures,
};
use crate::gameplay::model::GameState;
use crate::gameplay::ui_model::InGameUiModel;
use crate::gameplay::{GameplayError, runtime_error};
use sdl2::pixels::Color;
use sdl2::render::{Canvas, Texture, TextureCreator};
use sdl2::video::{Window, WindowContext};

/// Creates a native logical-window target rather than an enlarged800x600 image.
pub(super) fn new_target(creator:&TextureCreator<WindowContext>) -> Result<Texture<'_>,GameplayError> {
    let extent=crate::gameplay::display::map_size();
    creator.create_texture_target(None,extent.0,extent.1).map_err(|error|runtime_error(error.to_string()))
}
/// Reallocates only after actual logical-window resize; unchanged frames reuse it.
pub(super) fn refresh_target<'texture>(creator:&'texture TextureCreator<WindowContext>,frame:&mut Texture<'texture>) -> Result<(),GameplayError> {
    let extent=crate::gameplay::display::map_size(); let current=frame.query();
    if (current.width,current.height)!=extent { *frame=new_target(creator)?; }
    Ok(())
}

/// Composes one full-window frame and uploads it without presenting or file writes.
#[expect(
    clippy::too_many_arguments,
    reason = "Borrowed SDL resources and immutable scene state have independent owners"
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
    let font = font.into();
    let mut result = Ok(());
    canvas
        .with_texture_canvas(frame, |target| {
            result = configure_gameplay_canvas(target).and_then(|()| {
                render::draw_frame(target, textures, state, ui, camera, input, font)
            });
        })
        .map_err(|error| runtime_error(error.to_string()))?;
    result?;
    configure_gameplay_canvas(canvas)?;
    canvas.set_draw_color(Color::RGB(0, 0, 0));
    canvas.clear();
    // SAFETY: `frame` owns a live SDL texture on this renderer's thread. This
    // call only sets its sampling mode; SDL retains no borrowed Rust pointer.
    // rust-sdl2 0.37 does not yet wrap the SDL 2.0.12 texture filtering API.
    let status = unsafe {
        sdl2::sys::SDL_SetTextureScaleMode(
            frame.raw(),
            sdl2::sys::SDL_ScaleMode::SDL_ScaleModeLinear,
        )
    };
    if status != 0_i32 {
        return Err(runtime_error(sdl2::get_error()));
    }
    let destination = super::viewport::destination(canvas)?;
    canvas.copy(frame, None, destination).map_err(runtime_error)
}

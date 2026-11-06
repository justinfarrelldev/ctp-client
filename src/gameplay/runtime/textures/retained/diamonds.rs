//! Native, exact reusable preview/grid/hover line pixels, not immediate point streams.
use super::{super::GameplayTextures,Transform};
use crate::gameplay::{GameplayError,runtime_error,runtime::Camera};
use sdl2::{pixels::{Color,PixelFormatEnum},rect::Rect,render::{Canvas,Texture,BlendMode,TextureCreator},video::{Window,WindowContext}};
use alloc::collections::BTreeMap;
/// Original geometry/color plus exact native density.
type Key=(u32,u32,[u8;4],u32,u32);
/// Bounded renderer-owned generated shapes.
#[derive(Default)]
pub(super) struct Cache<'texture> {
    /// Native line shape images; no terrain/actor data is retained here.
    targets:BTreeMap<Key,Texture<'texture>>,
}
/// Returns false whenever exact old line clipping/blending must be preserved.
pub(in crate::gameplay::runtime) fn draw(canvas:&mut Canvas<Window>,textures:&GameplayTextures<'_>,camera:&Camera,x:i32,y:i32,color:Color)->Result<bool,GameplayError> {
    let Some(creator)=textures.creator else{return Ok(false);};
    if color.a!=255_u8 || !matches!(canvas.blend_mode(),BlendMode::None|BlendMode::Blend) {return Ok(false);}
    let density=|value:f32|[1_u16,2_u16,4_u16,8_u16].into_iter().find(|factor|f32::from(*factor).to_bits()==value.to_bits()).map(u32::from);
    let scale=canvas.scale();let Some(density)=density(scale.0).zip(density(scale.1)) else{return Ok(false);};
    let width=camera.tile_width().saturating_add(1_u32);let height=camera.tile_height().saturating_add(1_u32);let rect=Rect::new(x,y,width,height);
    let viewport=canvas.viewport();let full=Rect::new(0_i32,0_i32,viewport.width(),viewport.height());
    let visible=full.intersection(rect).and_then(|visible|canvas.clip_rect().map_or(Some(visible),|clip|visible.intersection(clip)));
    if visible.is_none() {canvas.set_draw_color(color);return Ok(true);}
    if width.saturating_mul(height).saturating_mul(density.0).saturating_mul(density.1).saturating_mul(4_u32)>4_u32*1024_u32*1024_u32 {return Ok(false);}
    let key=(width,height,[color.r,color.g,color.b,color.a],density.0,density.1);
    let mut cache=textures.retained.diamonds.try_borrow_mut().map_err(|error|runtime_error(error.to_string()))?;
    if !cache.targets.contains_key(&key) {
        /* ctp2_source/ctp2_code/gfx/tilesys/tiledmap.cpp::TiledMap::
         * DrawCityRadius and gfx/tilesys/TileHighlight.cpp::TiledMap::
         * DrawLegalMove establish runtime overlays (no LDL control/art).
         * Keep this client's EXISTING94x72 camera/ground-mask point adaptation;
         * this is pixel retention, not a new claim of full retail radius parity.
         * Preserve the CURRENT client's exact SDL line raster, including the
         * right/bottom endpoint pixels: width+1/height+1, at unchanged native
         * density. Unit/settler positions and fog remain live caller inputs.
         * Cull fully invisible overlays BEFORE fallback geometry submission;
         * clipped native masks still sample physical1:1, not a resampled shape.
         * Fractional density/alpha blending retains original line fallback.
         */
        let image=match bake(canvas,creator,camera,color,(width,height),density) {Ok(image)=>image,Err(_error)=>return Ok(false)};
        if cache.targets.len()>=16_usize {cache.targets.clear();}
        cache.targets.insert(key,image);
    }
    let image=cache.targets.get(&key).ok_or_else(||runtime_error("missing native diamond mask".to_owned()))?;
    canvas.copy(image,None,rect).map_err(runtime_error)?;canvas.set_draw_color(color);Ok(true)
}
/// Bake once using the unchanged renderer's own line algorithm, not a guessed Bresenham.
fn bake<'texture>(canvas:&mut Canvas<Window>,creator:&'texture TextureCreator<WindowContext>,camera:&Camera,color:Color,extent:(u32,u32),density:(u32,u32))->Result<Texture<'texture>,GameplayError> {
    let before=Transform::capture(canvas)?;let previous_color=canvas.draw_color();
    let mut image=creator.create_texture_target(PixelFormatEnum::RGBA8888,extent.0.saturating_mul(density.0),extent.1.saturating_mul(density.1)).map_err(|error|runtime_error(error.to_string()))?;image.set_blend_mode(BlendMode::Blend);
    let mut painted=Ok(());
    let switched=canvas.with_texture_canvas(&mut image,|target| {
        painted=target.set_scale(f32::from(u16::try_from(density.0).unwrap_or(1_u16)),f32::from(u16::try_from(density.1).unwrap_or(1_u16))).map_err(runtime_error).and_then(|()| {
            target.set_viewport(None);target.set_clip_rect(None);target.set_blend_mode(BlendMode::None);target.set_draw_color(Color::RGBA(0_u8,0_u8,0_u8,0_u8));target.clear();
            crate::gameplay::runtime::render::draw_tile_diamond(target,camera,0_i32,0_i32,color)
        });
    }).map_err(|error|runtime_error(error.to_string()));
    let restored=before.apply(canvas);canvas.set_draw_color(previous_color);switched.and(painted).and(restored)?;Ok(image)
}
#[cfg(test)]
mod tests;

//! Exact opaque source-pattern retention, independent of changing UI values.
use super::{super::GameplayTextures,Transform};
use crate::gameplay::{GameplayError,runtime_error,assets::rim::RgbaImage};
use sdl2::{rect::Rect,pixels::{Color,PixelFormatEnum},render::{Canvas,Texture,TextureCreator,BlendMode},video::{Window,WindowContext}};
use alloc::collections::{BTreeMap,VecDeque};
/// Separate immutable original and dynamic picture namespaces.
#[derive(Clone,Copy)]
pub(in crate::gameplay::runtime) enum Source<'name> {
    /// Startup-owned original UI art.
    Ui(&'name str),
    /// Lazy original picture data, not generated bevel/slider variants.
    Dynamic(&'name str),
}
impl Source<'_> {
    /// Namespace prevents raw and generated/beveled source aliases from colliding.
    fn key(self)->(bool,String) {match self {Self::Ui(name)=>(false,name.to_owned()),Self::Dynamic(name)=>(true,name.to_owned())}}
}
/// Complete recipe: namespace/name, logical dimensions, native density and modulation.
type Key=((bool,String),(u32,u32),(u32,u32),(u8,u8,u8));
/// Retained renderer-bound background expansions.
#[derive(Default)]
pub(super) struct Cache<'texture> {
    /// Actual opacity known from pixels at original upload, never guessed by filename.
    opacity:BTreeMap<(bool,String),bool>,
    /// Native expanded backgrounds and exact payload accounting.
    targets:BTreeMap<Key,(Texture<'texture>,usize)>,
    /// Bounded least-recently-used recipes.
    order:VecDeque<Key>,
    /// Aggregate native RGBA bytes, excluding small fixed metadata.
    bytes:usize,
    /// Successful background builds, not repeated copies.
    #[cfg(test)]
    builds:u32,
}
/// Records source opacity during its existing decode/upload, with no extra file reads.
pub(in crate::gameplay::runtime) fn note(textures:&GameplayTextures<'_>,source:Source<'_>,image:&RgbaImage) {
    textures.retained.patterns.borrow_mut().opacity.insert(source.key(),image.data.chunks_exact(4_usize).all(|pixel|pixel[3_usize]==255_u8));
}
/// Paints exact cached chrome; unknown/transparent/modulated-alpha art keeps original tiling.
pub(in crate::gameplay::runtime) fn draw(canvas:&mut Canvas<Window>,textures:&GameplayTextures<'_>,source:Source<'_>,rect:Rect)->Result<(),GameplayError> {
    let texture=match source {Source::Ui(name)=>textures.ui_texture(name),Source::Dynamic(name)=>textures.dynamic_ui.get(name)};
    let Some(texture)=texture else {return Ok(());};
    let original=|target:&mut Canvas<Window>|crate::gameplay::runtime::render::chrome::tile_texture(target,texture,rect.x(),rect.y(),rect.width(),rect.height());
    let Some(creator)=textures.creator else{return original(canvas);};
    let density=|value:f32|[1_u16,2_u16,4_u16,8_u16].into_iter().find(|factor|f32::from(*factor).to_bits()==value.to_bits()).map(u32::from);
    let scale=canvas.scale();let Some(density)=density(scale.0).zip(density(scale.1)) else{return original(canvas);};
    let namespace=source.key();
    let Ok(mut cache)=textures.retained.patterns.try_borrow_mut() else{return original(canvas);};
    if cache.opacity.get(&namespace)!=Some(&true) || texture.alpha_mod()!=255_u8 || !matches!(texture.blend_mode(),BlendMode::None|BlendMode::Blend) {return original(canvas);}
    let bytes=usize::try_from(rect.width()).ok().and_then(|width|usize::try_from(rect.height()).ok().and_then(|height|width.checked_mul(height))).and_then(|pixels|pixels.checked_mul(4_usize)).and_then(|bytes|bytes.checked_mul(usize::try_from(density.0.saturating_mul(density.1)).ok()?));
    let Some(bytes)=bytes.filter(|bytes|*bytes<=16_usize*1024_usize*1024_usize) else{return original(canvas);};
    let key=(namespace,(rect.width(),rect.height()),density,texture.color_mod());
    if !cache.targets.contains_key(&key) {
        /* ctp2_source/ctp2_code/ui/aui_ctp2/pattern.cpp::Pattern::Draw
         * repeats source art. Installed ctp2/ctp2_data/english/uidata/layouts/
         * ctp_template.ldl inherited patterns, controlpanel.ldl::{MainMenu,
         * ControlPanelWindow,RadarWindow} and editqueue.ldl::EditQueue.ItemsBox
         * supply caller-resolved pattern/src* fields and unchanged bounds. Expand this immutable opaque pattern once at the SAME
         * native integer density, not at a reduced UI/text resolution. Unknown
         * transparency/fractional density/additive blending keeps legacy copies.
         * Dynamic queue/hover/radar values must not rebuild thousands of quads.
         */
        while cache.targets.len()>=64_usize || cache.bytes.saturating_add(bytes)>64_usize*1024_usize*1024_usize {
            let Some(old)=cache.order.pop_front() else{break;};
            if let Some(entry)=cache.targets.remove(&old) {cache.bytes=cache.bytes.saturating_sub(entry.1);}
        }
        let expanded=match bake(canvas,creator,texture,(rect.width(),rect.height()),density) {Ok(image)=>image,Err(_error)=>return original(canvas)};
        cache.targets.insert(key.clone(),(expanded,bytes));cache.bytes=cache.bytes.saturating_add(bytes);
        #[cfg(test)] {cache.builds=cache.builds.saturating_add(1_u32);}
    }
    if let Some(index)=cache.order.iter().position(|old|*old==key) {cache.order.remove(index);}cache.order.push_back(key.clone());
    let expanded=&cache.targets.get(&key).ok_or_else(||runtime_error("missing expanded UI pattern".to_owned()))?.0;
    canvas.copy(expanded,None,rect).map_err(runtime_error)
}
/// Generates physical pixels once, with original tile cropping and caller state restoration.
fn bake<'texture>(canvas:&mut Canvas<Window>,creator:&'texture TextureCreator<WindowContext>,source:&Texture<'texture>,extent:(u32,u32),density:(u32,u32))->Result<Texture<'texture>,GameplayError> {
    let before=Transform::capture(canvas)?;let color=canvas.draw_color();
    let mut image=creator.create_texture_target(PixelFormatEnum::RGBA8888,extent.0.saturating_mul(density.0),extent.1.saturating_mul(density.1)).map_err(|error|runtime_error(error.to_string()))?;image.set_blend_mode(BlendMode::None);
    let mut painted=Ok(());
    let switched=canvas.with_texture_canvas(&mut image,|target| {
        painted=target.set_scale(f32::from(u16::try_from(density.0).unwrap_or(1_u16)),f32::from(u16::try_from(density.1).unwrap_or(1_u16))).map_err(runtime_error).and_then(|()| {
            target.set_viewport(None);target.set_clip_rect(None);target.set_draw_color(Color::RGB(0_u8,0_u8,0_u8));target.clear();
            crate::gameplay::runtime::render::chrome::tile_texture(target,source,0_i32,0_i32,extent.0,extent.1)
        });
    }).map_err(|error|runtime_error(error.to_string()));
    let restored=before.apply(canvas);canvas.set_draw_color(color);switched.and(painted).and(restored)?;Ok(image)
}
#[cfg(test)]
mod tests;

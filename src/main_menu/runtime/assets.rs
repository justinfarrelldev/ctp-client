//! Original CTP2 image loading from shared, once-materialized native RIM pixels.
use alloc::vec::Vec;
use std::path::Path;
use sdl2::{render::{BlendMode,Texture,TextureCreator},video::WindowContext};
use crate::main_menu::{MainMenuError,MenuAssetReference};
use super::{MENU_TEXTURE_FORMAT,runtime_error};
/// Native original RGBA image; menus deliberately retain unexpanded source channel samples.
pub(super) struct RgbaImage {
    /// Source width, never a lowered internal resolution.
    pub(super) width:u32,
    /// Source height.
    pub(super) height:u32,
    /// Exact RGBA row bytes.
    pub(super) pitch:usize,
    /// Consumer-owned pixels for existing chroma/bevel/fade operations.
    pub(super) data:Vec<u8>,
}
/// Creates the unchanged menu SDL upload from native RGBA pixels.
pub(super) fn create_texture_from_rgba<'texture>(texture_creator:&'texture TextureCreator<WindowContext>,image:&RgbaImage)->Result<Texture<'texture>,MainMenuError> {
    let mut texture=texture_creator.create_texture_streaming(MENU_TEXTURE_FORMAT,image.width,image.height).map_err(|error|runtime_error(error.to_string()))?;texture.update(None,&image.data,image.pitch).map_err(|error|runtime_error(error.to_string()))?;texture.set_blend_mode(BlendMode::Blend);Ok(texture)
}
/// Loads the same selected original background without reopening/redecoding its ZFS.
pub(super) fn load_rim_rgba(installation_root:&Path,asset:&MenuAssetReference)->Result<RgbaImage,MainMenuError> {load_rim_rgba_entry(installation_root,asset.archive_relative_path,asset.entry_name,None)}
/// Applies only the menu's preexisting chroma rule to canonical unexpanded samples.
pub(super) fn load_rim_rgba_entry(installation_root:&Path,archive_relative_path:&str,entry_name:&str,chroma_key:Option<(u8,u8,u8)>)->Result<RgbaImage,MainMenuError> {
    /* This is asset ownership, NOT new retail styling/geometry: existing
     * runtime/typography.rs and source LDL callers still choose all resources,
     * bounds and fonts. Shared private materialization retains EXACT unciv
     * RimImage::to_rgba_bytes values. Unlike gameplay/assets/rim.rs, menus did
     * NOT expand555/565 low bits; preserving that difference avoids a visual
     * brightness/chroma change. Each caller owns its modified output pixels.
     */
    let raster=crate::archive_cache::image(installation_root,archive_relative_path,entry_name).map_err(runtime_error)?;
    let pitch=usize::try_from(raster.width).map_err(|error|runtime_error(error.to_string()))?.checked_mul(4_usize).ok_or_else(||runtime_error("RIM pitch overflow".to_owned()))?;
    let mut data=raster.data;if let Some((red,green,blue))=chroma_key {apply_chroma_key_alpha(&mut data,red,green,blue);}
    Ok(RgbaImage{width:raster.width,height:raster.height,pitch,data})
}
/// Original exact raw-sample chroma test, before any gameplay-only channel expansion.
fn apply_chroma_key_alpha(data:&mut[u8],key_red:u8,key_green:u8,key_blue:u8) {
    for pixel in data.chunks_exact_mut(4_usize) {if pixel.first()==Some(&key_red)&&pixel.get(1_usize)==Some(&key_green)&&pixel.get(2_usize)==Some(&key_blue) {if let Some(alpha)=pixel.get_mut(3_usize) {*alpha=0_u8;}}}
}

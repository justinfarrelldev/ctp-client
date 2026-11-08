//! Shared exact-RGBA uploads; source dimensions, opacity and anchors stay intact.
use super::SpriteTexture;
use crate::gameplay::{
    GameplayError,
    assets::{rim::RgbaImage, sprite::SpriteFrame},
    runtime_error,
};
use sdl2::{
    pixels::PixelFormatEnum,
    render::{BlendMode, Texture, TextureCreator},
    video::WindowContext,
};

/// Converts RGBA into a pixel-exact alpha-blended SDL texture.
pub(super) fn texture_from_rgba<'texture>(
    creator: &'texture TextureCreator<WindowContext>,
    image: &RgbaImage,
) -> Result<Texture<'texture>, GameplayError> {
    texture_from_pixels(creator, image.width, image.height, &image.data, image.pitch)
}
/// Uploads borrowed RGBA pixels without cloning decoded sprite frames.
pub(super) fn texture_from_pixels<'texture>(
    creator: &'texture TextureCreator<WindowContext>,
    width: u32,
    height: u32,
    pixels: &[u8],
    pitch: usize,
) -> Result<Texture<'texture>, GameplayError> {
    let mut texture = creator
        .create_texture_static(PixelFormatEnum::RGBA32, width, height)
        .map_err(|error| runtime_error(error.to_string()))?;
    texture.set_blend_mode(BlendMode::Blend);
    texture
        .update(None, pixels, pitch)
        .map_err(|error| runtime_error(error.to_string()))?;
    Ok(texture)
}
/// Uploads a full-size frame and retains its original source anchor.
pub(super) fn texture_from_frame<'texture>(
    creator: &'texture TextureCreator<WindowContext>,
    frame: &SpriteFrame,
) -> Result<SpriteTexture<'texture>, GameplayError> {
    Ok(SpriteTexture {
        texture: texture_from_pixels(
            creator,
            u32::from(frame.width),
            u32::from(frame.height),
            &frame.rgba,
            usize::from(frame.width).saturating_mul(4_usize),
        )?,
        hotpoint: frame.hotpoint,
    })
}

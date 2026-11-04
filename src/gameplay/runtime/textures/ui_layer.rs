//! Reusable UI surface: never cache gameplay state or resize terrain textures.
use super::GameplayTextures;
use crate::gameplay::{GameplayError,runtime_error};
use sdl2::{pixels::PixelFormatEnum,render::{BlendMode,Texture}};

impl<'texture> GameplayTextures<'texture> {
    /// Temporarily releases the surface so painting can borrow the other assets.
    pub(in crate::gameplay::runtime) fn take_ui_layer(&mut self,extent:(u32,u32))->Result<Texture<'texture>,GameplayError> {
        if let Some(texture)=self.ui_layer.take().filter(|texture| {let size=texture.query();(size.width,size.height)==extent}) {return Ok(texture);}
        let creator=self.creator.ok_or_else(||runtime_error("missing UI texture creator".to_owned()))?;
        let mut texture=creator.create_texture_target(PixelFormatEnum::RGBA8888,extent.0,extent.1).map_err(|error|runtime_error(error.to_string()))?;
        texture.set_blend_mode(BlendMode::Blend);
        Ok(texture)
    }
    /// Retains just one surface, reused until virtual UI dimensions change.
    pub(in crate::gameplay::runtime) fn retain_ui_layer(&mut self,texture:Texture<'texture>) {self.ui_layer=Some(texture);}
}

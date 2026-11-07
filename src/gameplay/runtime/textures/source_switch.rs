//! Retained patternless ctp2_Switch pixels, no framebuffer readback or frame uploads.
/// Fully in-memory crop/chromakey/error contract, no original assets duplicated.
#[cfg(test)]
mod tests;
use super::{GameplayTextures, RgbaImage, Texture, art, texture_from_rgba};
use crate::gameplay::{GameplayError, asset_error};

/* Released ctp2_source/ctp2_code/ui/aui_ctp2/ctp2_Switch.cpp::DrawThis first draws its optional pattern,
 * then centered Icon image, THEN primitives_BevelRect16 against the actual pixels.
 * controlpanel.ldl::UNIT_TOGGLE_MEDIUM_SIZE/TransportSelect.Cargo0..4 have no
 * pattern, so shading a guessed parchment or omitting the bevel is incorrect.
 * Their immutable opaque upfg53 slot crop + optional original Icon is sufficient
 * to reproduce that exact32x24 source surface. Cache both switch states per crop
 * and Icon; HP remains a separate1px source child. No GPU readbacks, per-frame
 * asset reads/uploads, resolution changes or alternate icon art.
 */
impl<'texture> GameplayTextures<'texture> {
    /// Retain the exact source backdrop+icon surface with its after-image bevel.
    pub(in crate::gameplay::runtime) fn source_switch(
        &mut self,
        background: &str,
        area: (u32, u32, u32, u32),
        icon: Option<&str>,
        bevel: (u32, bool),
    ) -> Result<Option<&Texture<'texture>>, GameplayError> {
        let Some(creator) = self.creator else {
            return Ok(None);
        };
        let key = format!("source-switch:{background}:{area:?}:{icon:?}:{bevel:?}");
        if !self.dynamic_ui.contains_key(&key) {
            let source = match self.pictures.load(background) {
                Ok(image) => image,
                Err(error) if self.strict => return Err(error),
                Err(_error) => return Ok(None),
            };
            let mut image = crop(&source, area)?;
            if image
                .data
                .chunks_exact(4_usize)
                .any(|pixel| pixel[3_usize] != 255_u8)
            {
                return Err(asset_error(
                    "Source switch backdrop must establish opaque pixels".to_owned(),
                ));
            }
            if let Some(icon) = icon {
                let icon_source = match self.pictures.load(icon) {
                    Ok(decoded) => decoded,
                    Err(error) if self.strict => return Err(error),
                    Err(_error) => return Ok(None),
                };
                overlay(&mut image, &icon_source)?;
            }
            art::apply_original_bevel(&mut image, bevel.0, bevel.1);
            self.dynamic_ui
                .insert(key.clone(), texture_from_rgba(creator, &image)?);
        }
        Ok(self.dynamic_ui.get(&key))
    }
}
/// Checked native crop; malformed/truncated art cannot read outside a source row.
fn crop(
    source: &RgbaImage,
    (x, y, width, height): (u32, u32, u32, u32),
) -> Result<RgbaImage, GameplayError> {
    validate(source)?;
    if width == 0_u32
        || height == 0_u32
        || x.checked_add(width)
            .is_none_or(|right| right > source.width)
        || y.checked_add(height)
            .is_none_or(|bottom| bottom > source.height)
    {
        return Err(asset_error(
            "Source switch crop is outside its backdrop".to_owned(),
        ));
    }
    let pitch = usize::try_from(width)
        .ok()
        .and_then(|width| width.checked_mul(4_usize))
        .ok_or_else(|| asset_error("Source switch width overflow".to_owned()))?;
    let length = usize::try_from(height)
        .ok()
        .and_then(|height| height.checked_mul(pitch))
        .ok_or_else(|| asset_error("Source switch height overflow".to_owned()))?;
    let left = usize::try_from(x)
        .ok()
        .and_then(|x| x.checked_mul(4_usize))
        .ok_or_else(|| asset_error("Source switch crop offset overflow".to_owned()))?;
    let top = usize::try_from(y).map_err(|error| asset_error(error.to_string()))?;
    let mut data = vec![0_u8; length];
    for (row, output) in data.chunks_exact_mut(pitch).enumerate() {
        let start = top
            .checked_add(row)
            .and_then(|row| row.checked_mul(source.pitch))
            .and_then(|offset| offset.checked_add(left))
            .ok_or_else(|| asset_error("Source switch row overflow".to_owned()))?;
        let end = start
            .checked_add(pitch)
            .ok_or_else(|| asset_error("Source switch row length overflow".to_owned()))?;
        output.copy_from_slice(
            source
                .data
                .get(start..end)
                .ok_or_else(|| asset_error("Source switch backdrop is truncated".to_owned()))?,
        );
    }
    Ok(RgbaImage {
        width,
        height,
        pitch,
        data,
    })
}
/// Original Icon chromakey is binary; center a smaller natural image, never scale.
fn overlay(target: &mut RgbaImage, icon: &RgbaImage) -> Result<(), GameplayError> {
    validate(target)?;
    validate(icon)?;
    let left = target.width.saturating_sub(icon.width).div_euclid(2_u32);
    let top = target.height.saturating_sub(icon.height).div_euclid(2_u32);
    for y in 0_u32..icon.height.min(target.height) {
        for x in 0_u32..icon.width.min(target.width) {
            let source = offset(icon, x, y)?;
            let pixel = icon
                .data
                .get(source..source.saturating_add(4_usize))
                .ok_or_else(|| asset_error("Source switch icon is truncated".to_owned()))?;
            if pixel[3_usize] == 0_u8 {
                continue;
            }
            if pixel[3_usize] != 255_u8 {
                return Err(asset_error(
                    "Source switch Icon requires original binary chromakey".to_owned(),
                ));
            }
            let destination = offset(target, left.saturating_add(x), top.saturating_add(y))?;
            target
                .data
                .get_mut(destination..destination.saturating_add(4_usize))
                .ok_or_else(|| asset_error("Source switch destination is truncated".to_owned()))?
                .copy_from_slice(pixel);
        }
    }
    Ok(())
}
/// Validate the WHOLE decoded source before cropping/compositing any early row.
fn validate(image: &RgbaImage) -> Result<(), GameplayError> {
    let minimum = usize::try_from(image.width)
        .ok()
        .and_then(|width| width.checked_mul(4_usize))
        .ok_or_else(|| asset_error("Source switch image width overflow".to_owned()))?;
    let length = usize::try_from(image.height)
        .ok()
        .and_then(|height| height.checked_mul(image.pitch))
        .ok_or_else(|| asset_error("Source switch image height overflow".to_owned()))?;
    if minimum == 0_usize
        || image.height == 0_u32
        || image.pitch < minimum
        || image.data.len() < length
    {
        return Err(asset_error(
            "Source switch image dimensions/pitch/buffer are inconsistent".to_owned(),
        ));
    }
    Ok(())
}
/// Pixel indexing uses source pitch, never assumes a tightly packed malformed row.
fn offset(image: &RgbaImage, x: u32, y: u32) -> Result<usize, GameplayError> {
    usize::try_from(y)
        .ok()
        .and_then(|row| row.checked_mul(image.pitch))
        .and_then(|row| {
            usize::try_from(x)
                .ok()
                .and_then(|column| column.checked_mul(4_usize))
                .and_then(|column| row.checked_add(column))
        })
        .ok_or_else(|| asset_error("Source switch pixel offset overflow".to_owned()))
}

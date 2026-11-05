//! One renderer-owned source-raster black ground mask, without any hidden-world inputs.
use super::texture_from_pixels;
use crate::gameplay::{GameplayError,assets::tile::{TILE_PIXEL_WIDTH,TILE_PIXEL_HEIGHT,TILE_PIXEL_HEADROOM}};
use sdl2::{render::{Texture,TextureCreator},video::WindowContext};

/// Allocates/uploads once per live creator; missing creators keep the scanline fallback.
pub(super) fn retained<'texture,'cache>(creator:Option<&'texture TextureCreator<WindowContext>>,slot:&'cache mut Option<((u32,u32),Texture<'texture>)>,magnification:(u32,u32))->Result<Option<&'cache Texture<'texture>>,GameplayError> {
    let Some(creator)=creator else {return Ok(None);};
    if !(1_u32..=12_u32).contains(&magnification.0) || !(1_u32..=12_u32).contains(&magnification.1) {return Ok(None);}
    if slot.as_ref().is_none_or(|entry|entry.0!=magnification) {
        /* Released ctp2_source/ctp2_code/gfx/tilesys/tiledmap.cpp::
         * TiledMap::BlackTile selects DrawBlackTile/DrawBlackScaledLow, not the
         * concealed terrain's art. gfx/tilesys/tiledraw.cpp::TiledMap::DrawBlackTile
         * adds24px headroom and fills black; its partial-edge rejection is NOT
         * preserved (SDL clips the existing client's complete diamond correctly).
         * tileutils.cpp::tileutils_BorkifyTile uses
         * startX=(23-y)*2 for y<=23, otherwise (y-24)*2, endX=94-startX.
         * Preserve the client's existing exact94x48 staircase at24px headroom
         * in a94x72 transparent raster. Expand the raster by current zoom and
         * integer native density BEFORE upload: SDL software nearest stretching
         * at3x otherwise shifts some staircase edges by a pixel. Keep one mask
         * (bounded12x each axis); zoom/density changes replace it, not each tile.
         * Alpha255 only inside that ground; no
         * terrain, revision, player, hat, asset or server data can affect it.
         * Retaining one native texture instead of48 fill rectangles per tile
         * is a client submission optimization, not a changed retail rule/UI.
         */
        let width=usize::from(TILE_PIXEL_WIDTH);
        let headroom=usize::from(TILE_PIXEL_HEADROOM);
        let height=usize::from(TILE_PIXEL_HEIGHT);
        let sx=usize::try_from(magnification.0).map_or(1_usize,|value|value);
        let sy=usize::try_from(magnification.1).map_or(1_usize,|value|value);
        let pitch=width.saturating_mul(sx).saturating_mul(4_usize);
        let mut pixels=vec![0_u8;pitch.saturating_mul(headroom.saturating_add(height)).saturating_mul(sy)];
        for row in 0_usize..height {
            let inset=if row<24_usize {(23_usize.saturating_sub(row)).saturating_mul(2_usize)} else {row.saturating_sub(24_usize).saturating_mul(2_usize)};
            for sample_row in 0_usize..sy {
                for column in inset.saturating_mul(sx)..width.saturating_sub(inset).saturating_mul(sx) {
                    let alpha=headroom.saturating_add(row).saturating_mul(sy).saturating_add(sample_row).saturating_mul(pitch).saturating_add(column.saturating_mul(4_usize)).saturating_add(3_usize);
                    pixels[alpha]=255_u8;
                }
            }
        }
        let texture=texture_from_pixels(creator,u32::from(TILE_PIXEL_WIDTH).saturating_mul(magnification.0),u32::from(TILE_PIXEL_HEADROOM).saturating_add(u32::from(TILE_PIXEL_HEIGHT)).saturating_mul(magnification.1),&pixels,pitch)?;
        super::super::frame::texture_sampling(&texture,false)?;
        *slot=Some((magnification,texture));
    }
    Ok(slot.as_ref().map(|entry|&entry.1))
}

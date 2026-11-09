//! Complete queued source pixels through native terrain capacity/storage reuse.
use crate::gameplay::{
    model::{FogState, GameState, MapPoint, TerrainKind},
    runtime::{test_support::with_canvas, textures::GameplayTextures},
};
use sdl2::{
    pixels::{Color, PixelFormatEnum},
    rect::Rect,
};
use std::path::Path;

/// An early source copy remains queued while thousands of different recipes
/// evict/recycle its storage. `SDL_UpdateTexture` must preserve earlier reads;
/// compare the complete independent lazy-resource path, never tolerate pixels.
#[test]
fn recycled_terrain_storage_preserves_queued_source_copies_across_capacity() {
    let result = with_canvas((800_u32, 600_u32), |canvas| {
        let creator = canvas.texture_creator();
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2");
        let mut state = GameState::new(64_u16, 64_u16, 1_u8, 42_u64);
        let kinds = [
            TerrainKind::Plains,
            TerrainKind::Desert,
            TerrainKind::Forest,
            TerrainKind::Mountain,
            TerrainKind::Hills,
            TerrainKind::Swamp,
            TerrainKind::Water,
        ];
        for (index, tile) in state.tiles.iter_mut().enumerate() {
            let sample = u32::try_from(index)
                .map_err(|error| error.to_string())?
                .wrapping_mul(0x9e37_79b9_u32)
                .rotate_left(13_u32)
                .wrapping_mul(0x85eb_ca6b_u32);
            tile.terrain = kinds
                [usize::try_from(sample.rem_euclid(7_u32)).map_err(|error| error.to_string())?];
            tile.art_base_type = None;
            tile.fog = FogState::Visible;
        }
        let mut captures = Vec::new();
        for pooled in [false, true] {
            let mut textures =
                GameplayTextures::load(&root, &creator, true).map_err(|error| error.to_string())?;
            if pooled {
                textures.prepare_terrain_pool(2_u32);
            }
            canvas.set_draw_color(Color::RGB(37_u8, 53_u8, 71_u8));
            canvas.clear();
            let first = textures
                .terrain_texture(&state, MapPoint::new(0_u16, 0_u16))
                .map_err(|error| error.to_string())?
                .ok_or("first known terrain missing")?;
            canvas.copy(first, None, Rect::new(0_i32, 0_i32, 94_u32, 72_u32))?;
            for index in 0_usize..state.tiles.len() {
                let point = MapPoint::new(
                    u16::try_from(index.rem_euclid(64_usize)).map_err(|error| error.to_string())?,
                    u16::try_from(index.div_euclid(64_usize)).map_err(|error| error.to_string())?,
                );
                if textures
                    .terrain_texture(&state, point)
                    .map_err(|error| error.to_string())?
                    .is_none()
                {
                    return Err("known source missing during native capacity/recycling".to_owned());
                }
            }
            let last = textures
                .terrain_texture(&state, MapPoint::new(63_u16, 63_u16))
                .map_err(|error| error.to_string())?
                .ok_or("last known terrain missing")?;
            canvas.copy(last, None, Rect::new(200_i32, 100_i32, 94_u32, 72_u32))?;
            captures.push(canvas.read_pixels(None, PixelFormatEnum::RGBA32)?);
        }
        assert_eq!(
            captures[0_usize]
                .iter()
                .zip(&captures[1_usize])
                .position(|(old, new)| old != new),
            None,
            "all queued early/late terrain, original alpha/headroom/backdrop and outside pixels survive4096 source queries"
        );
        Ok(())
    });
    assert!(
        result.is_ok(),
        "complete native source reuse pixels: {result:?}"
    );
}

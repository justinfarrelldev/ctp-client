//! In-memory radar pixels, independent expected positions and clipping checks.

use super::draw_minimap;
use crate::gameplay::model::{FogState, GameState, TerrainKind};
use crate::gameplay::runtime::test_support::with_canvas;
use crate::gameplay::runtime::{Camera, layout, minimap_tests::world};
use sdl2::pixels::{Color, PixelFormatEnum};
use sdl2::rect::Rect;

#[test]
fn minimap_raster_is_camera_oriented_fog_safe_and_confined_for_all_world_types() {
    let result = with_canvas((800_u32, 600_u32), |canvas| {
        for (wrap_x, wrap_y) in [(false, false), (true, false), (true, true), (false, true)] {
            let mut state = world(wrap_x, wrap_y);
            // Independent projection samples, not positions obtained from Projection.
            // Center -> (20,15), right along screen -> (25,10), down -> (24,19).
            for (x, y, terrain, fog) in [
                (20_u16, 15_u16, TerrainKind::Plains, FogState::Visible),
                (25_u16, 10_u16, TerrainKind::Water, FogState::Explored),
                (24_u16, 19_u16, TerrainKind::Forest, FogState::Hidden),
            ] {
                let index = usize::from(y) * usize::from(state.width) + usize::from(x);
                let tile = state.tiles.get_mut(index).ok_or("fixture tile")?;
                tile.terrain = terrain;
                tile.fog = fog;
            }
            let mut camera = Camera::centered_on_selected(&state);
            camera.center_on(crate::gameplay::model::MapPoint::new(20_u16, 15_u16));
            canvas.set_draw_color(Color::RGB(7_u8, 11_u8, 13_u8));
            canvas.clear();
            let clip = Rect::new(5_i32, 400_i32, 190_u32, 190_u32);
            canvas.set_clip_rect(clip);
            let rect = layout::radar_map_rect();
            draw_minimap(canvas, &state, &camera, rect).map_err(|error| error.to_string())?;
            if canvas.clip_rect() != Some(clip) {
                return Err("radar changed caller clip".to_owned());
            }
            canvas.set_clip_rect(None);
            let pixels = canvas.read_pixels(None, PixelFormatEnum::RGBA32)?;
            for (x, y, terrain) in [
                (99_i32, 501_i32, Some(TerrainKind::Plains)),
                (124_i32, 501_i32, Some(TerrainKind::Water)),
                (99_i32, 511_i32, None),
            ] {
                let expected =
                    terrain.map_or(Color::RGB(0_u8, 0_u8, 0_u8), super::super::tile_color);
                let offset = usize::try_from((y * 800_i32 + x) * 4_i32)
                    .map_err(|error| error.to_string())?;
                if pixels.get(offset..offset + 3_usize)
                    != Some([expected.r, expected.g, expected.b].as_slice())
                {
                    return Err(format!(
                        "wrong radar color at {x},{y} for wrap {wrap_x}/{wrap_y}"
                    ));
                }
            }
            for y in 0_i32..600_i32 {
                for x in 0_i32..800_i32 {
                    if !rect.contains_point((x, y)) {
                        let offset = usize::try_from((y * 800_i32 + x) * 4_i32)
                            .map_err(|error| error.to_string())?;
                        if pixels.get(offset..offset + 3_usize)
                            != Some([7_u8, 11_u8, 13_u8].as_slice())
                        {
                            return Err("radar/viewport painted outside its control".to_owned());
                        }
                    }
                }
            }
        }
        Ok(())
    });
    assert!(result.is_ok(), "camera-oriented raster: {result:?}");
}

#[test]
fn minimap_raster_covers_large_world_without_grid_gaps_and_clears_old_pixels() {
    let result = with_canvas((800_u32, 600_u32), |canvas| {
        for (width, height) in [(1_u16, 1_u16), (240_u16, 480_u16)] {
            let mut state = GameState::new(width, height, 1_u8, 1_u64);
            state.units.clear();
            for tile in &mut state.tiles {
                tile.fog = FogState::Visible;
                tile.terrain = TerrainKind::Plains;
            }
            let mut camera = Camera::centered_on_selected(&state);
            camera.pan_pixels(100_000_i32, 100_000_i32);
            let rect = layout::radar_map_rect();
            draw_minimap(canvas, &state, &camera, rect).map_err(|error| error.to_string())?;
            let plains = super::super::tile_color(TerrainKind::Plains);
            for y in 495_i32..505_i32 {
                let pixels = canvas
                    .read_pixels(Rect::new(95_i32, y, 10_u32, 1_u32), PixelFormatEnum::RGBA32)?;
                if !pixels
                    .chunks_exact(4_usize)
                    .all(|pixel| pixel[..3_usize] == [plains.r, plains.g, plains.b])
                {
                    return Err("radar has gaps within known terrain".to_owned());
                }
            }
            for tile in &mut state.tiles {
                tile.fog = FogState::Hidden;
            }
            draw_minimap(canvas, &state, &camera, rect).map_err(|error| error.to_string())?;
            let pixels = canvas.read_pixels(rect, PixelFormatEnum::RGBA32)?;
            if !pixels
                .chunks_exact(4_usize)
                .all(|pixel| pixel[..3_usize] == [0_u8; 3_usize])
            {
                return Err("hidden terrain retains stale radar pixels".to_owned());
            }
        }
        Ok(())
    });
    assert!(result.is_ok(), "bounded/gapless radar: {result:?}");
}

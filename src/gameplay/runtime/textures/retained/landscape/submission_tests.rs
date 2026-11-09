//! Reproduce native submission work independently of clocks, files or services.
use crate::gameplay::{
    model::{FogState, GameState, MapPoint, TerrainKind},
    runtime::{Camera, test_support::with_canvas, textures::GameplayTextures},
};
use sdl2::pixels::{Color, PixelFormatEnum};

/// Cached chunk pixels still submitted every chunk on every unchanged frame.
#[test]
fn unchanged_ground_submits_one_native_copy_without_repainting_chunks() {
    let result = with_canvas((800_u32, 600_u32), |canvas| {
        let _screen = crate::gameplay::display::Scope::new((800_u32, 600_u32));
        let creator = canvas.texture_creator();
        let mut textures = GameplayTextures::with_creator_for_test(&creator);
        let mut state = GameState::new(64_u16, 48_u16, 1_u8, 42_u64);
        for tile in &mut state.tiles { tile.fog = FogState::Visible; }
        let camera = Camera::centered_on_selected(&state);
        let mut paints = 0_usize;
        for frame in 0_u8..2_u8 {
            canvas.set_draw_color(Color::RGB(0_u8, 0_u8, 0_u8));
            canvas.clear();
            let before = textures.retained.landscape.copies.get();
            super::draw(canvas, &mut textures, &state, &camera, |target, _, _| {
                paints = paints.saturating_add(1_usize);
                target.set_draw_color(Color::RGB(17_u8, 55_u8, 89_u8));
                target.clear();
                Ok(())
            }).map_err(|error| error.to_string())?;
            if frame == 1_u8 {
                assert_eq!(textures.retained.landscape.copies.get().saturating_sub(before), 1_usize,
                    "warm native ground must submit one completed viewport, not every cached chunk");
                assert_eq!(paints, textures.retained.landscape.creations,
                    "composition must not rerun the source chunk painter on an unchanged frame");
            }
        }
        Ok(())
    });
    assert!(result.is_ok(), "bounded retained ground submission: {result:?}");
}

/// Offscreen and unrelated receipts keep completed pixels, visible damage cannot.
#[test]
fn ground_presentation_matches_direct_chunks_through_damage_and_camera_changes() {
    let result = with_canvas((800_u32, 600_u32), |canvas| {
        let _screen = crate::gameplay::display::Scope::new((800_u32, 600_u32));
        let creator = canvas.texture_creator();
        let mut cached = GameplayTextures::with_creator_for_test(&creator);
        let mut reference = GameplayTextures::with_creator_for_test(&creator);
        let mut state = GameState::new(64_u16, 48_u16, 1_u8, 42_u64);
        for tile in &mut state.tiles { tile.fog = FogState::Visible; }
        let mut camera = Camera::centered_on_selected(&state);
        camera.center_on(MapPoint::new(30_u16, 22_u16));
        let input = crate::gameplay::runtime::MovementInputState::default();
        for step in 0_u8..6_u8 {
            match step {
                1_u8 => state.gold = 987_i32,
                2_u8 => state.tiles[0_usize].terrain = TerrainKind::Desert,
                3_u8 => state.tiles[22_usize * 64_usize + 30_usize].terrain = TerrainKind::Mountain,
                4_u8 => camera.pan_pixels(3_i32, 5_i32),
                5_u8 => camera.zoom_in(),
                _ => {}
            }
            canvas.set_draw_color(Color::RGB(0_u8, 0_u8, 0_u8));
            canvas.clear();
            crate::gameplay::runtime::render::terrain::draw_map_retained(canvas, &mut cached, &state, &camera, &input)
                .map_err(|error| error.to_string())?;
            let actual = canvas.read_pixels(None, PixelFormatEnum::RGBA32)?;
            canvas.set_draw_color(Color::RGB(0_u8, 0_u8, 0_u8));
            canvas.clear();
            crate::gameplay::runtime::render::terrain::draw_map(canvas, &mut reference, &state, &camera, &input)
                .map_err(|error| error.to_string())?;
            let expected = canvas.read_pixels(None, PixelFormatEnum::RGBA32)?;
            assert_eq!(actual.iter().zip(&expected).position(|(left, right)| left != right), None,
                "presentation must preserve every original ground/actor pixel at step{step}");
        }
        Ok(())
    });
    assert!(result.is_ok(), "native ground presentation reference: {result:?}");
}

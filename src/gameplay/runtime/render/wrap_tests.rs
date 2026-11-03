//! In-memory production map rendering across canonical seams; no files/services.
use super::{actor_hit_targets, draw_map};
use crate::gameplay::{
    model::{GameState, MapPoint},
    runtime::{Camera, MovementInputState, test_support::with_canvas, textures::GameplayTextures},
    server::ServerProjection,
};
use sdl2::{
    pixels::{Color, PixelFormatEnum},
    rect::Rect,
};
use serde_json::json;

/// Contrasting received opposite-edge terrain; everything else remains hidden.
fn fixture(wrap_x: bool, wrap_y: bool) -> GameState {
    let viewer:ServerProjection=serde_json::from_value(json!({
        "revision":1_i64,"turn":1_u32,"world":{"width":20_u16,"height":12_u16,"wrap_x":wrap_x,"wrap_y":wrap_y},
        "tiles":[{"id":"origin","x":0_u16,"y":0_u16,"terrain":"plains"},{"id":"x","x":19_u16,"y":0_u16,"terrain":"grassland"},{"id":"y","x":0_u16,"y":11_u16,"terrain":"desert"},{"id":"corner","x":19_u16,"y":11_u16,"terrain":"swamp"}]
    })).expect("received edge facts");
    GameState::from_server_projection(&viewer, 1_u8, 1_u64)
}

#[test]
fn repeated_ground_is_actual_opposite_tile_and_bounded_axes_stay_black() {
    let result = with_canvas((800_u32, 600_u32), |canvas| {
        let mut textures = GameplayTextures::without_assets_for_test();
        for (wrap_x, wrap_y) in [(false, false), (true, false), (true, true), (false, true)] {
            let state = fixture(wrap_x, wrap_y);
            let original = state.clone();
            let mut camera = Camera::centered_on_selected(&state);
            for zoom in 1_i32..=3_i32 {
                camera.center_on(MapPoint::new(0_u16, 0_u16));
                canvas.set_draw_color(Color::RGB(0_u8, 0_u8, 0_u8));
                canvas.clear();
                draw_map(
                    canvas,
                    &mut textures,
                    &state,
                    &camera,
                    &MovementInputState::default(),
                )
                .map_err(|error| error.to_string())?;
                for (x, y, point, enabled) in [
                    (
                        400_i32 - 47_i32 * zoom,
                        288_i32 - 24_i32 * zoom,
                        MapPoint::new(19_u16, 0_u16),
                        wrap_x,
                    ),
                    (
                        400_i32 + 47_i32 * zoom,
                        288_i32 - 24_i32 * zoom,
                        MapPoint::new(0_u16, 11_u16),
                        wrap_y,
                    ),
                    (
                        400_i32,
                        288_i32 - 48_i32 * zoom,
                        MapPoint::new(19_u16, 11_u16),
                        wrap_x && wrap_y,
                    ),
                ] {
                    let expected = if enabled {
                        super::tile_color(state.tile(point).ok_or("edge tile")?.terrain)
                    } else {
                        Color::RGB(0_u8, 0_u8, 0_u8)
                    };
                    let pixel = canvas
                        .read_pixels(Rect::new(x, y, 1_u32, 1_u32), PixelFormatEnum::RGBA32)?;
                    assert_eq!(
                        &pixel[..3_usize],
                        &[expected.r, expected.g, expected.b],
                        "actual canonical opposite ground, wrap {wrap_x}/{wrap_y}, zoom{zoom}"
                    );
                    assert_eq!(
                        camera.screen_to_tile(x, y),
                        enabled.then_some(point),
                        "ground and pick agree"
                    );
                }
                camera.zoom_in();
            }
            assert_eq!(
                state, original,
                "display repetition never discovers or duplicates canonical cells"
            );
        }
        Ok(())
    });
    assert!(
        result.is_ok(),
        "wrapped ground/pick framebuffer: {result:?}"
    );
}

#[test]
fn repeated_hidden_and_remembered_cells_keep_their_received_fog_state() {
    let result = with_canvas((800_u32, 600_u32), |canvas| {
        let mut state = fixture(true, true);
        let mut textures = GameplayTextures::without_assets_for_test();
        let mut camera = Camera::centered_on_selected(&state);
        camera.center_on(MapPoint::new(0_u16, 0_u16));
        for fog in [
            crate::gameplay::model::FogState::Hidden,
            crate::gameplay::model::FogState::Explored,
        ] {
            state.tiles[19_usize].fog = fog;
            draw_map(
                canvas,
                &mut textures,
                &state,
                &camera,
                &MovementInputState::default(),
            )
            .map_err(|error| error.to_string())?;
            let pixel = canvas.read_pixels(
                Rect::new(353_i32, 264_i32, 1_u32, 1_u32),
                PixelFormatEnum::RGBA32,
            )?;
            let color = super::tile_color(state.tiles[19_usize].terrain);
            let expected = if fog == crate::gameplay::model::FogState::Hidden {
                [0_u8, 0_u8, 0_u8, 255_u8]
            } else {
                let mut shaded = [color.r, color.g, color.b, 255_u8];
                crate::gameplay::assets::pixel::shade_explored(&mut shaded, true);
                shaded
            };
            assert_eq!(
                &pixel[..3_usize],
                &expected[..3_usize],
                "opposite-edge instance preserves fog, not inferred visibility"
            );
        }
        Ok(())
    });
    assert!(result.is_ok(), "wrapped fog framebuffer: {result:?}");
}

#[test]
fn repeated_source_actor_pixels_and_hit_targets_keep_one_canonical_identity() {
    let result = with_canvas((800_u32, 600_u32), |canvas| {
        let mut state = fixture(true, true);
        let viewer = state.viewer.as_mut().ok_or("viewer")?;
        viewer.units=serde_json::from_value(json!([{"id":"warrior","owner_id":"human","tile_id":"corner","type_id":"UNIT_WARRIOR","movement":100_u16}])).map_err(|error|error.to_string())?;
        state = GameState::from_server_projection(viewer, 1_u8, 1_u64);
        let creator = canvas.texture_creator();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2");
        let mut textures =
            GameplayTextures::load(&root, &creator, true).map_err(|error| error.to_string())?;
        let mut camera = Camera::centered_on_selected(&state);
        camera.center_on(MapPoint::new(0_u16, 0_u16));
        let mut movement = MovementInputState::default();
        let mut empty = state.clone();
        empty.units.clear();
        empty.selected_unit = None;
        draw_map(canvas, &mut textures, &empty, &camera, &movement)
            .map_err(|error| error.to_string())?;
        let baseline = canvas.read_pixels(None, PixelFormatEnum::RGBA32)?;
        draw_map(canvas, &mut textures, &state, &camera, &movement)
            .map_err(|error| error.to_string())?;
        let targets = actor_hit_targets(&mut textures, &state, &camera, &movement)
            .map_err(|error| error.to_string())?;
        let unit = state.units.first().ok_or("one canonical warrior")?;
        let hit = targets
            .iter()
            .find(|hit| {
                hit.id == unit.id
                    && hit.canonical == MapPoint::new(19_u16, 11_u16)
                    && hit.bounds.x < 450_i32
                    && hit.bounds.x > 300_i32
                    && hit.bounds.y < 288_i32
                    && hit.bounds.y > 100_i32
            })
            .ok_or("visible opposite-corner actor needs its actual source hit target")?;
        let mask = hit.mask.as_ref().ok_or("original source alpha mask")?;
        let pixels = canvas.read_pixels(None, PixelFormatEnum::RGBA32)?;
        let mut sample = None;
        for y in hit.bounds.y.max(0_i32)
            ..hit
                .bounds
                .y
                .saturating_add(
                    i32::try_from(hit.bounds.height).map_err(|error| error.to_string())?,
                )
                .min(600_i32)
        {
            for x in hit.bounds.x.max(0_i32)
                ..hit
                    .bounds
                    .x
                    .saturating_add(
                        i32::try_from(hit.bounds.width).map_err(|error| error.to_string())?,
                    )
                    .min(800_i32)
            {
                let offset = usize::try_from((y * 800_i32 + x) * 4_i32)
                    .map_err(|error| error.to_string())?;
                if mask.hit(hit.bounds, x, y, hit.flipped)
                    && pixels[offset..offset + 3_usize] != baseline[offset..offset + 3_usize]
                {
                    sample = Some((x, y));
                }
            }
        }
        let (x, y) = sample
            .ok_or("opposite-corner source actor must actually change opaque framebuffer pixels")?;
        assert!(
            targets
                .iter()
                .all(|candidate| (candidate.id, candidate.canonical) == (unit.id, unit.position)),
            "periodic source masks never fabricate another actor identity"
        );
        movement.record_presented(&state, targets);
        assert_eq!(
            movement.presented_unit_at(&state, x, y),
            Some(unit.id),
            "native alpha-aware picking uses the actually drawn repeated body"
        );
        Ok(())
    });
    assert!(
        result.is_ok(),
        "wrapped source actor framebuffer: {result:?}"
    );
}

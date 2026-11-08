//! Full native pixel oracle against the unchanged ground/actor source painter.
use crate::gameplay::{
    model::GameState,
    runtime::{Camera, MovementInputState, test_support::with_canvas, textures::GameplayTextures},
    server::ServerProjection,
};
use sdl2::pixels::{Color, PixelFormatEnum};
use serde_json::{Value, json};
use std::path::Path;

/// Actual installed art is read only; every map/order/receipt is explicit in RAM.
fn projection(wrapped: bool) -> Value {
    let tiles = (0_u16..12_u16).flat_map(|y| (0_u16..16_u16).map(move |x| json!({
        "id":format!("t{x}-{y}"),"x":x,"y":y,
        "terrain":if x.rem_euclid(5_u16)==0_u16 {"TERRAIN_WATER_SHALLOW"} else if y.rem_euclid(3_u16)==0_u16 {"TERRAIN_FOREST"} else {"TERRAIN_PLAINS"},
        "owner_id":"human"
    }))).collect::<Vec<_>>();
    json!({"revision":7_i64,"turn":1_u32,"world":{"width":16_i64,"height":12_i64,"wrap_x":wrapped,"wrap_y":wrapped},
        "players":[{"id":"human","color_index":0_u8},{"id":"other","color_index":1_u8}],"viewer_player_id":"human",
        "tiles":tiles,"rules":{"terrain_improvements":[{"id":"TILEIMP_FARMS","build_turns":3_u32}]},
        "units":[{"id":"shadow-warrior","owner_id":"human","type_id":"UNIT_WARRIOR","tile_id":"t7-5","health":10_i64,"max_health":10_i64,"movement":100_i16,"max_movement":100_i16}]})
}

/// Local fog/art/border/overlay changes and duplicate precedence must not leave
/// stale pixels, including neighboring transitions and periodic seam instances.
#[test]
fn selective_receipt_damage_keeps_original_terrain_and_moving_shadow_pixels() {
    let result = with_canvas((960_u32, 640_u32), |canvas| {
        let _screen = crate::gameplay::display::Scope::new((960_u32, 640_u32));
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2");
        let creator = canvas.texture_creator();
        for wrapped in [false, true] {
            let mut cached =
                GameplayTextures::load(&root, &creator, true).map_err(|error| error.to_string())?;
            let mut original =
                GameplayTextures::load(&root, &creator, true).map_err(|error| error.to_string())?;
            let mut wire = projection(wrapped);
            let mut previous: Option<GameState> = None;
            let mut input = MovementInputState::default();
            let initial: ServerProjection =
                serde_json::from_value(wire.clone()).map_err(|error| error.to_string())?;
            let mut camera = Camera::centered_on_selected(&GameState::from_server_projection(
                &initial, 1_u8, 42_u64,
            ));
            for step in 0_u64..9_u64 {
                mutate(&mut wire, step);
                let received: ServerProjection =
                    serde_json::from_value(wire.clone()).map_err(|error| error.to_string())?;
                let mut state = GameState::from_server_projection(&received, 1_u8, 42_u64);
                state.popups.clear();
                if let Some(before) = previous.as_ref() {
                    for unit in &state.units {
                        input.actors.remember(unit.id, &[unit.position]);
                    }
                    input.actors.reconcile(before, &state);
                }
                if step == 5_u64 {
                    camera.zoom_in();
                }
                if step == 8_u64 {
                    camera.pan_pixels(257_i32, 129_i32);
                }
                for elapsed in [0_u64, 80_u64, 180_u64] {
                    input
                        .actors
                        .begin_frame(step.saturating_mul(400_u64).saturating_add(elapsed));
                    canvas.set_draw_color(Color::RGB(0_u8, 0_u8, 0_u8));
                    canvas.clear();
                    crate::gameplay::runtime::render::terrain::draw_map_retained(
                        canvas,
                        &mut cached,
                        &state,
                        &camera,
                        &input,
                    )
                    .map_err(|error| error.to_string())?;
                    let actual = canvas.read_pixels(None, PixelFormatEnum::RGBA32)?;
                    canvas.set_draw_color(Color::RGB(0_u8, 0_u8, 0_u8));
                    canvas.clear();
                    crate::gameplay::runtime::render::terrain::draw_map(
                        canvas,
                        &mut original,
                        &state,
                        &camera,
                        &input,
                    )
                    .map_err(|error| error.to_string())?;
                    let expected = canvas.read_pixels(None, PixelFormatEnum::RGBA32)?;
                    assert_eq!(
                        actual
                            .iter()
                            .zip(&expected)
                            .position(|(left, right)| left != right),
                        None,
                        "all terrain/SPR shadow pixels at wrapped={wrapped}, receipt={step}, elapsed={elapsed}"
                    );
                    assert_eq!(
                        cached.retained.landscape.dependencies.len(),
                        cached.retained.landscape.chunks.len(),
                        "every retained image AND black entry owns its bounded dependency footprint"
                    );
                }
                previous = Some(state);
            }
        }
        Ok(())
    });
    assert!(
        result.is_ok(),
        "source terrain/shadow damage oracle: {result:?}"
    );
}

/// Retained terrain must preserve source grid/border strokes and fog alpha
/// at inner256px seams, including negative pans and larger zoom halos.
#[test]
fn terrain_retention_matches_grid_border_fog_pixels_at_every_zoom_and_seam() {
    let result = with_canvas((960_u32, 640_u32), |canvas| {
        let _screen = crate::gameplay::display::Scope::new((960_u32, 640_u32));
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("ctp2");
        let creator = canvas.texture_creator();
        for wrapped in [false, true] {
            let mut wire = projection(wrapped);
            for (index, tile) in wire["tiles"]
                .as_array_mut()
                .ok_or("source tiles")?
                .iter_mut()
                .enumerate()
            {
                if index.rem_euclid(5_usize) == 0_usize {
                    tile["owner_id"] = json!("other");
                }
                if index.rem_euclid(7_usize) == 0_usize {
                    tile["stale"] = json!(true);
                }
            }
            let received: ServerProjection =
                serde_json::from_value(wire).map_err(|error| error.to_string())?;
            let mut state = GameState::from_server_projection(&received, 1_u8, 42_u64);
            state.popups.clear();
            state.filters.grid = true;
            let mut cached =
                GameplayTextures::load(&root, &creator, true).map_err(|error| error.to_string())?;
            let mut original =
                GameplayTextures::load(&root, &creator, true).map_err(|error| error.to_string())?;
            let initial = Camera::centered_on_selected(&state);
            let input = MovementInputState::default();
            for zoom in 1_u8..=3_u8 {
                let mut base = initial;
                for _step in 1_u8..zoom {
                    base.zoom_in();
                }
                for (dx, dy) in [
                    (-1_i32, -1_i32),
                    (1_i32, 1_i32),
                    (255_i32, 255_i32),
                    (257_i32, 129_i32),
                ] {
                    let mut camera = base;
                    camera.pan_pixels(dx, dy);
                    canvas.set_draw_color(Color::RGB(0_u8, 0_u8, 0_u8));
                    canvas.clear();
                    crate::gameplay::runtime::render::terrain::draw_map_retained(
                        canvas,
                        &mut cached,
                        &state,
                        &camera,
                        &input,
                    )
                    .map_err(|error| error.to_string())?;
                    let actual = canvas.read_pixels(None, PixelFormatEnum::RGBA32)?;
                    canvas.set_draw_color(Color::RGB(0_u8, 0_u8, 0_u8));
                    canvas.clear();
                    crate::gameplay::runtime::render::terrain::draw_map(
                        canvas,
                        &mut original,
                        &state,
                        &camera,
                        &input,
                    )
                    .map_err(|error| error.to_string())?;
                    let expected = canvas.read_pixels(None, PixelFormatEnum::RGBA32)?;
                    assert_eq!(
                        actual
                            .iter()
                            .zip(&expected)
                            .position(|(left, right)| left != right),
                        None,
                        "every grid/border/fog source pixel wrapped={wrapped}, zoom={zoom}, pan={dx},{dy}"
                    );
                }
            }
        }
        Ok(())
    });
    assert!(
        result.is_ok(),
        "retained terrain source pixels: {result:?}"
    );
}
/// Only explicit projected changes; not a client-side rule/visibility simulation.
fn mutate(wire: &mut Value, step: u64) {
    let tile = 5_usize.saturating_mul(16_usize).saturating_add(7_usize);
    match step {
        1_u64 => wire["tiles"][tile]["stale"] = json!(true),
        2_u64 => {
            wire["tiles"][tile]["stale"] = json!(false);
            wire["tiles"][tile]["terrain"] = json!("TERRAIN_DESERT");
        }
        3_u64 => {
            wire["tiles"][tile]["overlays"] =
                json!([{"improvement_id":"TILEIMP_FARMS","remaining":0_u32}]);
        }
        4_u64 => wire["tiles"][tile]["owner_id"] = json!("other"),
        5_u64 => wire["tiles"][tile]["river"] = json!(true),
        6_u64 => {
            wire["tiles"][tile]["x"] = json!(8_u16);
            wire["tiles"][tile]["ruin"] = json!(true);
        }
        7_u64 => {
            let mut duplicate = wire["tiles"][tile].clone();
            duplicate["owner_id"] = json!("human");
            wire["tiles"]
                .as_array_mut()
                .expect("explicit tiles")
                .push(duplicate);
        }
        8_u64 => {
            let tiles = wire["tiles"].as_array_mut().expect("explicit tiles");
            let last = tiles.len().saturating_sub(1_usize);
            tiles.swap(tile, last);
        }
        _ => {}
    }
    wire["units"][0_usize]["tile_id"] = json!(if step.rem_euclid(2_u64) == 0_u64 {
        "t7-5"
    } else {
        "t8-5"
    });
}

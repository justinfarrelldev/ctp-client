//! Exact observation dependency work belongs to the immutable frame, not each tile.
use crate::gameplay::{model::GameState, runtime::{Camera, MovementInputState, test_support::with_canvas, textures::GameplayTextures}, server::ServerProjection};

#[test]
fn actual_map_frames_prepare_observed_indices_once_instead_of_per_visible_tile() {
    let result = with_canvas((800, 600), |canvas| {
        for (wrap_x, wrap_y) in [(false, false), (true, false), (true, true)] {
            let projection: ServerProjection = serde_json::from_value(serde_json::json!({
                "revision":1_i64,"turn":1_u32,
                "world":{"min_x":0_u16,"min_y":0_u16,"width":20_u16,"height":12_u16,"wrap_x":wrap_x,"wrap_y":wrap_y},
                "tiles":[{"id":"a","x":6_u16,"y":4_u16,"terrain":"plains"},{"id":"b","x":7_u16,"y":4_u16,"terrain":"plains"}]
            })).map_err(|error| error.to_string())?;
            let state = GameState::from_server_projection(&projection, 1, 42);
            let mut textures = GameplayTextures::without_assets_for_test();
            let mut camera = Camera::for_test_identity();
            camera.constrain(&state);
            super::terrain::draw_map(canvas, &mut textures, &state, &camera, &MovementInputState::default()).map_err(|error| error.to_string())?;
            if textures.observation_preparations_for_test() != 1 {
                return Err(format!("expected one preparation per actual flat/Earth/donut frame, got {}", textures.observation_preparations_for_test()));
            }
            super::terrain::draw_map(canvas, &mut textures, &state, &camera, &MovementInputState::default()).map_err(|error| error.to_string())?;
            if textures.observation_preparations_for_test() != 2 {
                return Err(format!("two frames must prepare exactly twice, got {}", textures.observation_preparations_for_test()));
            }
        }
        Ok(())
    });
    assert!(result.is_ok(), "fileless actual map preparation: {result:?}");
}

//! Native, fileless camera/radar directional regression; no server or game orders.
use crate::gameplay::{
    model::{GameState, MapPoint},
    runtime::{Camera, layout, test_support::with_canvas},
    server::ServerProjection,
};
use sdl2::{
    pixels::{Color, PixelFormatEnum},
    rect::Rect,
    render::Canvas,
    video::Window,
};

/// Independently bound the actual white viewport pixels, not the projection API.
fn white_bounds(
    canvas: &mut Canvas<Window>,
    state: &GameState,
    camera: &Camera,
) -> Result<Rect, String> {
    canvas.set_draw_color(Color::BLACK);
    canvas.clear();
    super::draw_minimap(canvas, state, camera, layout::radar_map_rect())
        .map_err(|error| error.to_string())?;
    let plot = layout::radar_map_rect();
    let pixels = canvas.read_pixels(Some(plot), PixelFormatEnum::RGBA32)?;
    let mut low_x = i32::MAX;
    let mut low_y = i32::MAX;
    let mut high_x = i32::MIN;
    let mut high_y = i32::MIN;
    for (index, pixel) in pixels.chunks_exact(4_usize).enumerate() {
        if pixel.get(..3_usize) != Some([255_u8; 3_usize].as_slice()) {
            continue;
        }
        let column = u32::try_from(index)
            .map_err(|error| error.to_string())?
            .rem_euclid(plot.width());
        let row = u32::try_from(index)
            .map_err(|error| error.to_string())?
            .div_euclid(plot.width());
        let x = i32::try_from(column).map_err(|error| error.to_string())?;
        let y = i32::try_from(row).map_err(|error| error.to_string())?;
        low_x = low_x.min(x);
        high_x = high_x.max(x);
        low_y = low_y.min(y);
        high_y = high_y.max(y);
    }
    let width = high_x
        .checked_sub(low_x)
        .and_then(|value| value.checked_add(1_i32))
        .and_then(|value| u32::try_from(value).ok())
        .ok_or("missing white viewport width")?;
    let height = high_y
        .checked_sub(low_y)
        .and_then(|value| value.checked_add(1_i32))
        .and_then(|value| u32::try_from(value).ok())
        .ok_or("missing white viewport height")?;
    Ok(Rect::new(low_x, low_y, width, height))
}

/// Released `RadarMap::MapToPixel/RenderViewRect` and `TiledMap::ScrollMap` use
/// matching screen axes. New explicit request restores directional agreement,
/// rather than cosmetically moving an outline away from the actual camera.
#[test]
fn camera_down_moves_native_radar_rectangle_only_down_and_right_only_right() {
    let result = with_canvas((800_u32, 600_u32), |canvas| {
        for (wrap_x, wrap_y) in [(false, false), (true, false), (false, true), (true, true)] {
            let received:ServerProjection=serde_json::from_value(serde_json::json!({"revision":1_i64,"turn":1_u32,"world":{"min_x":7_i64,"min_y":9_i64,"width":96_i64,"height":80_i64,"wrap_x":wrap_x,"wrap_y":wrap_y},"tiles":[]})).map_err(|error|error.to_string())?;
            let state = GameState::from_server_projection(&received, 1_u8, 1_u64);
            let original = state.clone();
            let mut camera = Camera::centered_on_selected(&state);
            for _zoom in 0_u8..3_u8 {
                camera.center_on(MapPoint::new(55_u16, 49_u16));
                let before = white_bounds(canvas, &state, &camera)?;
                camera.pan_pixels(
                    0_i32,
                    i32::try_from(camera.tile_height())
                        .map_err(|error| error.to_string())?
                        .saturating_mul(4_i32),
                );
                let down = white_bounds(canvas, &state, &camera)?;
                assert_eq!(
                    down.x(),
                    before.x(),
                    "downward pan must not move minimap sideways ({wrap_x}/{wrap_y})"
                );
                assert!(
                    down.y() > before.y(),
                    "downward pan moves white rectangle down"
                );
                camera.center_on(MapPoint::new(55_u16, 49_u16));
                camera.pan_pixels(
                    i32::try_from(camera.tile_width())
                        .map_err(|error| error.to_string())?
                        .saturating_mul(4_i32),
                    0_i32,
                );
                let right = white_bounds(canvas, &state, &camera)?;
                assert_eq!(
                    right.y(),
                    before.y(),
                    "rightward pan must not move minimap vertically"
                );
                assert!(
                    right.x() > before.x(),
                    "rightward pan moves white rectangle right"
                );
                camera.zoom_in();
            }
            assert_eq!(
                state, original,
                "camera-only rendering cannot alter received facts"
            );
        }
        Ok(())
    });
    assert!(
        result.is_ok(),
        "native camera/radar directional agreement: {result:?}"
    );
}

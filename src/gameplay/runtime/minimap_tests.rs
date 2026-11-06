//! Fileless native minimap navigation; no server, files or canonical mutations.

use super::{Camera, MovementInputState, handle_event};
use crate::gameplay::model::{FogState, GameState, MapPoint};
use crate::gameplay::server::ServerProjection;
use crate::gameplay::ui_model::InGameUiModel;
use sdl2::event::Event;
use sdl2::mouse::{MouseButton, MouseState};
use serde_json::json;

/// Public bounds only: navigation must also work where no terrain is known.
pub(super) fn world(wrap_x: bool, wrap_y: bool) -> GameState {
    let projection: ServerProjection = serde_json::from_value(json!({
        "revision": 1_i64, "turn": 1_u32,
        "world": {"min_x":0_u16,"min_y":0_u16,"width":40_u16,"height":30_u16,
                  "wrap_x":wrap_x,"wrap_y":wrap_y}, "tiles":[]
    }))
    .expect("public topology");
    let mut state = GameState::from_server_projection(&projection, 1_u8, 1_u64);
    state.popups.clear();
    state
}

/// Independent rational cell oracle from screen-aligned diagonal coordinates.
/// Pixel-center fractions are solved before canonical bounds/minimum admission;
/// never call production Projection to manufacture expected terrain or hits.
pub(super) fn reference_cell(plot: sdl2::rect::Rect, x:i32, y:i32, minimum:MapPoint, width:u16, height:u16)->Option<MapPoint> {
    if !plot.contains_point((x,y)) || width==0_u16 || height==0_u16 {return None;}
    let span=i64::from(width).checked_add(i64::from(height))?;
    let common=2_i64.checked_mul(i64::from(plot.width()))?.checked_mul(i64::from(plot.height()))?;
    let a=i64::from(x.checked_sub(plot.x())?).checked_mul(2_i64)?.checked_add(1_i64)?.checked_mul(span)?.checked_mul(i64::from(plot.height()))?;
    let b=i64::from(y.checked_sub(plot.y())?).checked_mul(2_i64)?.checked_add(1_i64)?.checked_mul(span)?.checked_mul(i64::from(plot.width()))?;
    let shift=i64::from(height).checked_mul(common)?;
    let denominator=common.checked_mul(2_i64)?;
    let column=a.checked_add(b)?.checked_sub(shift)?.div_euclid(denominator);
    let row=b.checked_sub(a)?.checked_add(shift)?.div_euclid(denominator);
    if column<0_i64 || row<0_i64 || column>=i64::from(width) || row>=i64::from(height) {return None;}
    Some(MapPoint::new(minimum.x.checked_add(u16::try_from(column).ok()?)?, minimum.y.checked_add(u16::try_from(row).ok()?)?))
}

/// Native left press/release, rather than a direct camera helper call.
fn button(down: bool, x: i32, y: i32) -> Event {
    if down {
        Event::MouseButtonDown {
            timestamp: 0_u32,
            window_id: 0_u32,
            which: 0_u32,
            mouse_btn: MouseButton::Left,
            clicks: 1_u8,
            x,
            y,
        }
    } else {
        Event::MouseButtonUp {
            timestamp: 0_u32,
            window_id: 0_u32,
            which: 0_u32,
            mouse_btn: MouseButton::Left,
            clicks: 1_u8,
            x,
            y,
        }
    }
}

/// Injects a held or unheld motion exactly as SDL dispatch sees it.
fn motion(x: i32, y: i32, held: bool) -> Event {
    Event::MouseMotion {
        timestamp: 0_u32,
        window_id: 0_u32,
        which: 0_u32,
        mousestate: MouseState::from_sdl_state(u32::from(held)),
        x,
        y,
        xrel: 0_i32,
        yrel: 0_i32,
    }
}

#[test]
fn minimap_click_and_drag_center_camera_for_every_topology_without_discovery() {
    for (wrap_x, wrap_y) in [(false, false), (true, false), (true, true), (false, true)] {
        let mut state = world(wrap_x, wrap_y);
        let original = state.clone();
        let mut ui = InGameUiModel::default();
        let mut camera = Camera::centered_on_selected(&state);
        let mut input = MovementInputState::default();
        // Full 174x174 plot at (12,414), now using the main camera's x-y/x+y
        // axes. These independent pixel samples still select canonical cells.
        handle_event(
            &button(true, 99_i32, 501_i32),
            &mut state,
            &mut ui,
            &mut camera,
            &mut input,
            None,
        );
        assert_eq!(
            camera.screen_to_tile(400_i32, 288_i32),
            Some(MapPoint::new(20_u16, 15_u16)),
            "radar press centers hidden public cell for wrap {wrap_x}/{wrap_y}"
        );
        handle_event(
            &motion(111_i32, 515_i32, true),
            &mut state,
            &mut ui,
            &mut camera,
            &mut input,
            None,
        );
        assert_eq!(
            camera.screen_to_tile(400_i32, 288_i32),
            Some(MapPoint::new(25_u16, 15_u16)),
            "held radar drag follows the displayed camera orientation"
        );
        handle_event(
            &button(false, 111_i32, 515_i32),
            &mut state,
            &mut ui,
            &mut camera,
            &mut input,
            None,
        );
        let after = camera;
        handle_event(
            &motion(99_i32, 501_i32, true),
            &mut state,
            &mut ui,
            &mut camera,
            &mut input,
            None,
        );
        assert_eq!(camera, after, "release ends radar capture");
        assert_eq!(
            state, original,
            "camera navigation never changes authoritative facts"
        );
        assert!(
            state.tiles.iter().all(|tile| tile.fog == FogState::Hidden),
            "navigation cannot discover terrain"
        );
    }
}

#[test]
fn minimap_release_uses_final_pointer_position_at_every_zoom_with_units_selected() {
    let mut state = world(true, true);
    let units = GameState::new(40_u16, 30_u16, 1_u8, 1_u64);
    state.units = units.units;
    state.selected_unit = units.selected_unit;
    let original = state.clone();
    let mut ui = InGameUiModel::default();
    let mut camera = Camera::centered_on_selected(&state);
    let mut input = MovementInputState::default();
    for _zoom in 0_u8..3_u8 {
        for (x, y, target) in [
            (111_i32, 515_i32, MapPoint::new(25_u16, 15_u16)),
            (86_i32, 416_i32, MapPoint::new(0_u16, 0_u16)),
            (111_i32, 585_i32, MapPoint::new(39_u16, 29_u16)),
        ] {
            handle_event(
                &button(true, 99_i32, 501_i32),
                &mut state,
                &mut ui,
                &mut camera,
                &mut input,
                None,
            );
            handle_event(
                &button(false, x, y),
                &mut state,
                &mut ui,
                &mut camera,
                &mut input,
                None,
            );
            assert_eq!(
                camera.screen_to_tile(400_i32, 288_i32),
                Some(target),
                "release samples final pointer, including public edges"
            );
            assert_eq!(
                state, original,
                "navigation cannot move or reselect actual units"
            );
            assert!(
                !input.has_drag() && !input.radar_drag,
                "release leaves no order gesture"
            );
        }
        camera.zoom_in();
    }
}

#[test]
fn minimap_projection_spans_full_control_and_honors_public_origins_and_extremes() {
    use super::radar::Projection;
    for (width, height) in [
        (1_u16, 1_u16),
        (1_u16, 60_u16),
        (60_u16, 1_u16),
        (40_u16, 30_u16),
        (240_u16, 480_u16),
        (u16::MAX, 1_u16),
    ] {
        let mut state = world(true, true);
        let viewer = state.viewer.as_mut().expect("projection");
        let bounds = viewer.interface.world.as_mut().expect("world");
        bounds.width = i64::from(width);
        bounds.height = i64::from(height);
        let projection = Projection::new(&state).expect("all valid dimensions");
        let plot=super::layout::radar_map_rect();
        assert_eq!(projection.plot(),plot,"no aspect-fitted small plot or changed control scale");
        for y in plot.y()..plot.bottom() {for x in plot.x()..plot.right() {
            assert_eq!(projection.tile_at(x,y),reference_cell(plot,x,y,MapPoint::new(0_u16,0_u16),width,height),"entire chart inverse including canonical voids/extreme aspect ratio");
        }}
        assert_eq!(
            projection.tile_at(0_i32, 500_i32),
            None,
            "border is not terrain"
        );
        if width == 40_u16 {
            let center = projection.pixel(MapPoint::new(20_u16, 15_u16));
            let east = projection.pixel(MapPoint::new(24_u16, 15_u16));
            let south = projection.pixel(MapPoint::new(20_u16, 19_u16));
            assert!(
                east.0 > center.0 && east.1 > center.1,
                "canonical X follows the main map's southeast axis"
            );
            assert!(
                south.0 < center.0 && south.1 > center.1,
                "canonical Y follows the main map's southwest axis"
            );
            assert_eq!(
                projection.tile_at(99_i32, 501_i32),
                Some(MapPoint::new(20_u16, 15_u16)),
                "inverse is ground oriented"
            );
        }
    }
    let mut state = world(false, false);
    let bounds = state
        .viewer
        .as_mut()
        .expect("projection")
        .interface
        .world
        .as_mut()
        .expect("world");
    bounds.min_x = 7_i64;
    bounds.min_y = 9_i64;
    let shifted = Projection::new(&state).expect("nonzero public origin");
    assert_eq!(
        shifted.tile_at(99_i32, 501_i32),
        Some(MapPoint::new(27_u16, 24_u16)),
        "preceding storage cells excluded"
    );
    state
        .viewer
        .as_mut()
        .expect("projection")
        .interface
        .world
        .as_mut()
        .expect("world")
        .width = 0_i64;
    assert!(
        Projection::new(&state).is_none(),
        "invalid received bounds never fall back to guessed dimensions"
    );
    let mut empty = GameState::new(1_u16, 1_u16, 1_u8, 1_u64);
    empty.width = 0_u16;
    assert!(
        Projection::new(&empty).is_none(),
        "zero legacy extent cannot divide"
    );
}

#[test]
fn minimap_capture_cancels_on_release_focus_modals_and_missing_button() {
    use sdl2::event::WindowEvent;
    for cancel in [
        button(false, 400_i32, 300_i32),
        motion(99_i32, 501_i32, false),
        Event::Window {
            timestamp: 0_u32,
            window_id: 0_u32,
            win_event: WindowEvent::FocusLost,
        },
        Event::Window {
            timestamp: 0_u32,
            window_id: 0_u32,
            win_event: WindowEvent::Leave,
        },
        Event::Window {
            timestamp: 0_u32,
            window_id: 0_u32,
            win_event: WindowEvent::Hidden,
        },
    ] {
        let mut state = world(true, true);
        let mut ui = InGameUiModel::default();
        let mut camera = Camera::centered_on_selected(&state);
        let mut input = MovementInputState::default();
        handle_event(
            &button(true, 99_i32, 501_i32),
            &mut state,
            &mut ui,
            &mut camera,
            &mut input,
            None,
        );
        assert!(input.radar_drag, "press captures only radar gesture");
        handle_event(
            &motion(400_i32, 300_i32, true),
            &mut state,
            &mut ui,
            &mut camera,
            &mut input,
            None,
        );
        let before = camera;
        handle_event(&cancel, &mut state, &mut ui, &mut camera, &mut input, None);
        handle_event(
            &motion(124_i32, 501_i32, true),
            &mut state,
            &mut ui,
            &mut camera,
            &mut input,
            None,
        );
        assert_eq!(camera, before, "canceled or outside drag never pans/orders");
        assert!(
            !input.radar_drag && !input.has_drag(),
            "no unit or radar capture remains"
        );
    }
    for blocked in 0_u8..4_u8 {
        let mut state = world(true, false);
        let mut ui = InGameUiModel::default();
        match blocked {
            0_u8 => state.filters.radar = false,
            1_u8 => ui.open_menu = Some(crate::gameplay::ui_model::MenuCategory::Options),
            2_u8 => ui.map_info = Some(MapPoint::new(0_u16, 0_u16)),
            _ => ui.management.open(
                crate::gameplay::ui_model::management::ManagerKind::Graphics,
                &state,
                None,
            ),
        }
        let mut camera = Camera::centered_on_selected(&state);
        let before = camera;
        let mut input = MovementInputState::default();
        handle_event(
            &button(true, 99_i32, 501_i32),
            &mut state,
            &mut ui,
            &mut camera,
            &mut input,
            None,
        );
        handle_event(
            &motion(124_i32, 501_i32, true),
            &mut state,
            &mut ui,
            &mut camera,
            &mut input,
            None,
        );
        assert_eq!(camera, before, "hidden/modal radar cannot move camera");
        assert!(!input.radar_drag, "modal cannot begin radar capture");
    }
}

#[test]
fn minimap_toolbar_frame_and_map_origin_motion_do_not_start_radar_drag() {
    for (x, y) in [
        (99_i32, 380_i32),
        (99_i32, 400_i32),
        (11_i32, 500_i32),
        (186_i32, 501_i32),
        (12_i32, 414_i32), // Outside the canonical parallelogram, not terrain.
    ] {
        let mut state = world(false, false);
        let mut ui = InGameUiModel::default();
        let mut camera = Camera::centered_on_selected(&state);
        let before = camera;
        let mut input = MovementInputState::default();
        handle_event(
            &button(true, x, y),
            &mut state,
            &mut ui,
            &mut camera,
            &mut input,
            None,
        );
        handle_event(
            &motion(99_i32, 501_i32, true),
            &mut state,
            &mut ui,
            &mut camera,
            &mut input,
            None,
        );
        assert_eq!(
            camera, before,
            "only an actual radar terrain press captures"
        );
        assert!(
            !input.radar_drag,
            "map-origin/missed radar gestures cannot become camera drags"
        );
    }
}

#[test]
fn minimap_viewport_tracks_camera_pan_and_zoom_not_selected_units() {
    use super::radar::Projection;
    let mut state = world(true, true);
    let projection = Projection::new(&state).expect("world projection");
    let mut camera = Camera::centered_on_selected(&state);
    camera.center_on(MapPoint::new(20_u16, 15_u16));
    let initial = projection.viewport(&camera).expect("viewport");
    for zoom in 1_u8..=3_u8 {
        let (x, y) = projection.pixel(MapPoint::new(20_u16, 15_u16));
        let view = projection.viewport(&camera).expect("viewport at each zoom");
        assert!(
            view.contains_point((x, y)),
            "real camera target within viewport at zoom {zoom}"
        );
        camera.zoom_in();
        camera.center_on(MapPoint::new(20_u16, 15_u16));
    }
    let zoomed = projection.viewport(&camera).expect("zoomed");
    assert!(
        zoomed.width() < initial.width() && zoomed.height() < initial.height(),
        "zoom shrinks viewport, not radar world"
    );
    camera.center_on(MapPoint::new(30_u16, 15_u16));
    let panned = projection.viewport(&camera).expect("panned");
    assert!(
        panned.x() > zoomed.x() && panned.y() > zoomed.y(),
        "canonical-X recenter follows the same southeast axis on map and radar"
    );
    state.units.clear();
    assert_eq!(
        projection.viewport(&camera),
        Some(panned),
        "selection does not own viewport"
    );
}

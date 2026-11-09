//! Fileless regressions for canonical seam picking, commands and received motion.
use super::{Camera, animation::ActorAnimations, journeys};
use crate::gameplay::{
    model::{GameState, MapPoint},
    server::ServerProjection,
};
use serde_json::json;

/// Exact public topology and current viewer-owned actor, with no live service.
fn world(wrap_x: bool, wrap_y: bool) -> GameState {
    let viewer: ServerProjection = serde_json::from_value(json!({
        "revision":1_i64,"turn":1_u32,"world":{"width":20_u16,"height":12_u16,"wrap_x":wrap_x,"wrap_y":wrap_y},
        "contract":{"version":2_u32,"features":{}},
        "tiles":[{"id":"origin","x":0_u16,"y":0_u16,"terrain":"plains"}],
        "units":[{"id":"warrior","owner_id":"human","tile_id":"origin","movement":100_u16}],
        "action_intents":[{"route":"move","entity_id":"warrior","fields":["unit_id","target_x","target_y"],"payload":{"unit_id":"warrior"}}]
    })).expect("mock topology");
    GameState::from_server_projection(&viewer, 1_u8, 1_u64)
}

#[test]
fn camera_rebases_periods_without_losing_pan_residue_or_clamping_wrapped_axes() {
    for (wrap_x, wrap_y) in [(false, false), (true, false), (true, true), (false, true)] {
        let state = world(wrap_x, wrap_y);
        let mut camera = Camera::centered_on_selected(&state);
        camera.center_on(MapPoint::new(0_u16, 0_u16));
        for step in 1_u16..=1000_u16 {
            camera.pan_pixels(47_i32, 24_i32);
            camera.constrain(&state);
            let expected = if wrap_x {
                step % 20_u16
            } else {
                step.min(19_u16)
            };
            assert_eq!(
                camera.screen_to_tile(400_i32, 288_i32),
                Some(MapPoint::new(expected, 0_u16)),
                "X movement never stops on wrapped edge"
            );
        }
        camera.center_on(MapPoint::new(0_u16, 0_u16));
        for step in 1_u16..=1000_u16 {
            camera.pan_pixels(-47_i32, 24_i32);
            camera.constrain(&state);
            let expected = if wrap_y {
                step % 12_u16
            } else {
                step.min(11_u16)
            };
            assert_eq!(
                camera.screen_to_tile(400_i32, 288_i32),
                Some(MapPoint::new(0_u16, expected)),
                "Y movement respects only its own flag"
            );
        }
        camera.center_on(MapPoint::new(5_u16, 5_u16));
        camera.pan_pixels(3_i32, 2_i32);
        let before = camera;
        camera.constrain(&state);
        assert_eq!(camera, before, "no whole-tile snapping on sub-tile pan");
    }
}

#[test]
fn radar_viewport_fragments_include_exactly_the_seams_enabled_on_the_main_map() {
    for (wrap_x, wrap_y) in [(false, false), (true, false), (true, true), (false, true)] {
        let mut state = world(wrap_x, wrap_y);
        let domain=state.viewer.as_mut().expect("viewer").interface.world.as_mut().expect("world");domain.width=96_i64;domain.height=80_i64;
        let mut camera = Camera::centered_on_selected(&state);
        camera.center_on(MapPoint::new(0_u16, 0_u16));
        let projection = super::radar::Projection::new(&state).expect("public radar domain");
        let fragments = projection.viewports(&camera);
        assert_eq!(fragments.len(),(1_usize+usize::from(wrap_x)).saturating_mul(1_usize+usize::from(wrap_y)),"one primary source rectangle splits ONLY supported axes");
        let plot=super::layout::radar_map_rect();
        assert!(fragments.iter().all(|view|view.clipped_bounds().is_some_and(|bounds|plot.contains_rect(bounds))),"no navigation fragment outside source chart");
        // RadarMap::RenderViewRect is a navigation BOUNDING rectangle, not
        // exact cell visibility. Do not classify conservative corner coverage
        // as a physical gameplay seam; picking/movement tests own that proof.
    }
}

#[test]
fn wrapped_diamond_picking_uses_the_other_side_at_all_zooms() {
    for (wrap_x, wrap_y) in [(false, false), (true, false), (true, true), (false, true)] {
        let state = world(wrap_x, wrap_y);
        let mut camera = Camera::centered_on_selected(&state);
        camera.constrain(&state);
        for zoom in 1_i32..=3_i32 {
            let (x, y) = camera.tile_click_center_to_screen(MapPoint::new(0_u16, 0_u16));
            assert_eq!(
                camera.screen_to_tile(x - 47_i32 * zoom, y - 24_i32 * zoom),
                wrap_x.then_some(MapPoint::new(19_u16, 0_u16)),
                "negative X picks only when X wraps"
            );
            assert_eq!(
                camera.screen_to_tile(x + 47_i32 * zoom, y - 24_i32 * zoom),
                wrap_y.then_some(MapPoint::new(0_u16, 11_u16)),
                "negative Y picks only when Y wraps"
            );
            camera.zoom_in();
        }
    }
}

#[test]
fn adjacent_seam_request_is_canonical_and_still_requires_advertised_authority() {
    let state = world(true, false);
    let unit = &state.units[0_usize];
    let target = MapPoint::new(19_u16, 0_u16);
    let request =
        journeys::request(&state, unit.id, &[target]).expect("advertised adjacent seam intent");
    assert_eq!(
        request,
        (
            "move",
            json!({"unit_id":"warrior","target_x":19_u16,"target_y":0_u16})
        ),
        "no negative coordinates or fabricated route IDs"
    );
    let flat = world(false, false);
    assert!(
        journeys::request(&flat, flat.units[0_usize].id, &[target]).is_none(),
        "flat edge is not adjacent"
    );
}

#[test]
fn confirmed_seam_motion_is_one_tile_not_a_cross_world_teleport() {
    let before = world(true, true);
    let old = before.units[0_usize].clone();
    let mut after = before.clone();
    after.units[0_usize].position = MapPoint::new(19_u16, 11_u16);
    let mut camera = Camera::centered_on_selected(&before);
    camera.constrain(&before);
    let mut actors = ActorAnimations::default();
    actors.confirm(&[old], &after, &[after.units[0_usize].position]);
    actors.begin_frame(0_u64);
    let pose = actors.pose(&after.units[0_usize], &camera, 500_u64);
    assert!(pose.moving, "accepted seam step animates");
    let end = camera.tile_to_screen(after.units[0_usize].position);
    assert_eq!(
        (end.0 - pose.position.0, end.1 - pose.position.1),
        (0_i32, -48_i32),
        "short wrapped delta, not 19/11 tiles"
    );
}

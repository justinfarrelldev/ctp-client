//! Periodic display instances of canonical viewer facts, never duplicated game state.
use super::{
    Camera, GameState, MENU_BAR_HEIGHT, MapPoint, TILE_HEIGHT, TILE_STEP_X, TILE_STEP_Y,
    view_center, painter_order,
};

/* Released ctp2_source/ctp2_code/gfx/tilesys/tiledmap.cpp::{ScrollMap,
 * CalculateWrap,CalculateHatWrap} normalize the view and draw opposite-edge
 * tiles; gfx/tilesys/maputils.cpp::maputils_WrapPoint supplies retail coordinate
 * normalization while ScrollMap gates travel with IsXwrap/IsYwrap.
 * TiledMap/TileSet use terrain art, not an LDL map widget. The server Cartesian
 * axes project as x-y/x+y: X period -> (width*47,width*24), Y period ->
 * (-height*47,height*24), at unchanged zoom. Rebase only whole periods, keeping
 * pan residue and avoiding integer exhaustion. Repetition reveals no new facts.
 */
/// Rebase periodic axes, clamp bounded axes, and refresh public topology.
pub(super) fn constrain(camera: &mut Camera, state: &GameState) {
    camera.topology = crate::gameplay::model::topology::Topology::from_state(state);
    let Some(topology) = camera.topology else {
        return;
    };
    let (x, y) = signed_at(*camera, view_center().0, view_center().1);
    let minimum = topology.minimum();
    let maximum = topology.maximum();
    let (width, height) = topology.size();
    let (wrap_x, wrap_y) = topology.wraps();
    let target_x = if wrap_x {
        i32::from(minimum.x)
            .saturating_add(x.saturating_sub(i32::from(minimum.x)).rem_euclid(width))
    } else {
        x.clamp(
            i32::from(minimum.x),
            i32::from(maximum.x).saturating_sub(1_i32),
        )
    };
    let target_y = if wrap_y {
        i32::from(minimum.y)
            .saturating_add(y.saturating_sub(i32::from(minimum.y)).rem_euclid(height))
    } else {
        y.clamp(
            i32::from(minimum.y),
            i32::from(maximum.y).saturating_sub(1_i32),
        )
    };
    let (dx, dy) = project_delta(
        *camera,
        target_x.saturating_sub(x),
        target_y.saturating_sub(y),
    );
    camera.offset_x = camera.offset_x.saturating_sub(dx);
    camera.offset_y = camera.offset_y.saturating_sub(dy);
}
/// Projects signed display coordinates, before canonical normalization.
pub(super) fn signed_to_screen(camera: Camera, x: i32, y: i32) -> (i32, i32) {
    let (dx, dy) = project_delta(camera, x, y);
    (
        dx.saturating_add(camera.offset_x),
        dy.saturating_add(camera.offset_y)
            .saturating_add(i32::try_from(MENU_BAR_HEIGHT).unwrap_or(24_i32)),
    )
}
/// Projects a displacement without camera/menu translation.
const fn project_delta(camera: Camera, x: i32, y: i32) -> (i32, i32) {
    (
        x.saturating_sub(y)
            .saturating_mul(TILE_STEP_X.saturating_mul(camera.zoom)),
        x.saturating_add(y)
            .saturating_mul(TILE_STEP_Y.saturating_mul(camera.zoom)),
    )
}
/// Signed inverse estimate; exact diamond tests decide pixel ownership.
fn signed_at(camera: Camera, x: i32, y: i32) -> (i32, i32) {
    let dx = i64::from(x)
        .saturating_sub(i64::from(camera.offset_x))
        .saturating_sub(i64::from(TILE_STEP_X.saturating_mul(camera.zoom)));
    let dy = i64::from(y)
        .saturating_sub(i64::from(camera.offset_y))
        .saturating_sub(i64::from(MENU_BAR_HEIGHT))
        .saturating_sub(i64::from(
            TILE_HEIGHT
                .saturating_sub(TILE_STEP_Y)
                .saturating_mul(camera.zoom),
        ));
    let sx = i64::from(TILE_STEP_X.saturating_mul(camera.zoom));
    let sy = i64::from(TILE_STEP_Y.saturating_mul(camera.zoom));
    let a = dx.saturating_mul(sy);
    let b = dy.saturating_mul(sx);
    let denominator = 2_i64.saturating_mul(sx).saturating_mul(sy).max(1_i64);
    let half = denominator.div_euclid(2_i64);
    (
        i32::try_from(
            a.saturating_add(b)
                .saturating_add(half)
                .div_euclid(denominator),
        )
        .unwrap_or(0_i32),
        i32::try_from(
            b.saturating_sub(a)
                .saturating_add(half)
                .div_euclid(denominator),
        )
        .unwrap_or(0_i32),
    )
}
/// Conservative visible range; 256px retains overhanging actor domains.
pub(super) fn visible_bounds(camera: Camera) -> (i32, i32, i32, i32) {
    let (width,height)=crate::gameplay::display::map_signed();
    let corners = [
        signed_at(camera, -256_i32, -256_i32),
        signed_at(camera, width.saturating_add(256_i32), -256_i32),
        signed_at(camera, -256_i32, height.saturating_add(256_i32)),
        signed_at(camera, width.saturating_add(256_i32), height.saturating_add(256_i32)),
    ];
    corners.into_iter().fold(
        (i32::MAX, i32::MIN, i32::MAX, i32::MIN),
        |(low_x, high_x, low_y, high_y), (x, y)| {
            (
                low_x.min(x.saturating_sub(2_i32)),
                high_x.max(x.saturating_add(2_i32)),
                low_y.min(y.saturating_sub(2_i32)),
                high_y.max(y.saturating_add(2_i32)),
            )
        },
    )
}
/// Translates a canonical domain into a signed periodic display instance.
const fn translated(camera: Camera, x: i32, y: i32) -> Camera {
    let (dx, dy) = project_delta(camera, x, y);
    Camera {
        offset_x: camera.offset_x.saturating_add(dx),
        offset_y: camera.offset_y.saturating_add(dy),
        ..camera
    }
}
/// All domains intersecting the viewport, including both sides of small worlds.
pub(super) fn copies(camera: Camera) -> Vec<Camera> {
    let Some(topology) = camera.topology else {
        return vec![camera];
    };
    let (wrap_x, wrap_y) = topology.wraps();
    if !wrap_x && !wrap_y {
        return vec![camera];
    }
    let (low_x, high_x, low_y, high_y) = visible_bounds(camera);
    let minimum = topology.minimum();
    let (width, height) = topology.size();
    let columns = if wrap_x {
        (
            low_x.saturating_sub(i32::from(minimum.x)).div_euclid(width),
            high_x
                .saturating_sub(i32::from(minimum.x))
                .div_euclid(width),
        )
    } else {
        (0_i32, 0_i32)
    };
    let rows = if wrap_y {
        (
            low_y
                .saturating_sub(i32::from(minimum.y))
                .div_euclid(height),
            high_y
                .saturating_sub(i32::from(minimum.y))
                .div_euclid(height),
        )
    } else {
        (0_i32, 0_i32)
    };
    let mut instances = Vec::new();
    for row in rows.0..=rows.1 {
        for column in columns.0..=columns.1 {
            instances.push(translated(
                camera,
                column.saturating_mul(width),
                row.saturating_mul(height),
            ));
        }
    }
    instances
}
/// Viewport-bounded terrain sorted globally in isometric depth order.
pub(super) fn visible_tiles(camera: Camera, state: &GameState) -> Vec<(MapPoint, Camera)> {
    let Some(topology) = camera.topology else {
        return painter_order(state.width, state.height)
            .map(|point| (point, camera))
            .collect();
    };
    let (low_x, high_x, low_y, high_y) = visible_bounds(camera);
    let mut instances = Vec::new();
    for y in low_y..=high_y {
        for x in low_x..=high_x {
            let Some(point) = topology.normalize(x, y) else {
                continue;
            };
            let (screen_x, screen_y) = signed_to_screen(camera, x, y);
            if screen_x >= crate::gameplay::display::map_signed().0
                || screen_y >= crate::gameplay::display::map_signed().1
                || screen_x.saturating_add(i32::try_from(camera.tile_width()).unwrap_or(0_i32))
                    <= 0_i32
                || screen_y.saturating_add(i32::try_from(camera.tile_height()).unwrap_or(0_i32))
                    <= 0_i32
            {
                continue;
            }
            instances.push((
                x.saturating_add(y),
                x,
                point,
                translated(
                    camera,
                    x.saturating_sub(i32::from(point.x)),
                    y.saturating_sub(i32::from(point.y)),
                ),
            ));
        }
    }
    instances.sort_by_key(|&(depth, x, _, _)| (depth, x));
    instances
        .into_iter()
        .map(|(_, _, point, instance)| (point, instance))
        .collect()
}
/// Shortest public leg displacement at this zoom, not traversal permission.
pub(super) fn leg_delta(camera: Camera, from: MapPoint, to: MapPoint) -> (i32, i32) {
    let (dx, dy) = camera.topology.map_or_else(
        || {
            (
                i32::from(to.x).saturating_sub(i32::from(from.x)),
                i32::from(to.y).saturating_sub(i32::from(from.y)),
            )
        },
        |topology| topology.delta(from, to),
    );
    project_delta(camera, dx, dy)
}

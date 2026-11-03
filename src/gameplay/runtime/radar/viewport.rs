//! Rational camera footprints in the full-area canonical radar chart.
use super::{Camera, Projection};
use crate::gameplay::ui_model::MENU_BAR_HEIGHT;
use sdl2::rect::Rect;

/* Released ctp2_source/ctp2_code/ui/aui_ctp2/radarmap.cpp::
 * RadarMap::RenderViewRect reads TiledMap::GetMapViewRect and splits supported
 * seams. controlpanel.ldl::RadarWindow.RadarMap owns one complete world chart.
 * Our Cartesian X/Y chart maps the existing isometric viewport to a slanted
 * footprint, not an axis-aligned box. Test pixel centers against the actual
 * screen rectangle before unioning periodic copies; clipping separate box
 * outlines caused the screenshot's floating L fragments. No scaling/art or
 * terrain/discovery changes are involved. All products fit i64 for validated
 * u16 domains, the 174px chart and existing i32 camera offsets.
 */
/// One periodic camera footprint sampled exactly in radar pixel-center space.
#[derive(Debug, Clone, Copy)]
pub(in crate::gameplay::runtime) struct Footprint {
    /// Shared full-area chart and canonical origin.
    projection: Projection,
    /// Displayed canonical-minimum ground center in main-map screen pixels.
    origin: (i32, i32),
    /// Isometric pixel steps at the current existing integer zoom.
    steps: (i64, i64),
    /// Conservative chart envelope for cheap whole-footprint rejection.
    envelope: Rect,
}
impl Footprint {
    /// Tests the actual screen viewport, not the footprint's bounding envelope.
    pub(in crate::gameplay::runtime) fn contains_point(self, (x, y): (i32, i32)) -> bool {
        let plot = self.projection.plot;
        if !plot.contains_point((x, y)) {
            return false;
        }
        let width = i64::from(plot.width());
        let height = i64::from(plot.height());
        let half = width.saturating_mul(height);
        let u = i64::from(x)
            .saturating_sub(i64::from(plot.x()))
            .saturating_mul(2_i64)
            .saturating_add(1_i64)
            .saturating_mul(i64::from(self.projection.width))
            .saturating_mul(height)
            .saturating_sub(half);
        let v = i64::from(y)
            .saturating_sub(i64::from(plot.y()))
            .saturating_mul(2_i64)
            .saturating_add(1_i64)
            .saturating_mul(i64::from(self.projection.height))
            .saturating_mul(width)
            .saturating_sub(half);
        let denominator = half.saturating_mul(2_i64);
        let screen_x = i64::from(self.origin.0)
            .saturating_mul(denominator)
            .saturating_add(self.steps.0.saturating_mul(u.saturating_sub(v)));
        let screen_y = i64::from(self.origin.1)
            .saturating_mul(denominator)
            .saturating_add(self.steps.1.saturating_mul(u.saturating_add(v)));
        screen_x >= 0_i64
            && screen_x < 800_i64.saturating_mul(denominator)
            && screen_y >= i64::from(MENU_BAR_HEIGHT).saturating_mul(denominator)
            && screen_y < 600_i64.saturating_mul(denominator)
    }
}
/// Projects main-screen corners into chart pixels using exact inverse camera axes.
fn footprint(projection: Projection, camera: &Camera) -> Option<Footprint> {
    let origin = camera.tile_click_center_to_screen(projection.minimum);
    let sx = i64::from(camera.tile_width().div_euclid(2_u32));
    let sy = i64::from(camera.tile_height().div_euclid(3_u32));
    let half = sx.checked_mul(sy)?;
    let denominator = half.checked_mul(2_i64)?;
    let project = |x: i32, y: i32| -> Option<(i32, i32)> {
        let a = i64::from(x)
            .checked_sub(i64::from(origin.0))?
            .checked_mul(sy)?;
        let b = i64::from(y)
            .checked_sub(i64::from(origin.1))?
            .checked_mul(sx)?;
        Some((
            projection.plot.x().checked_add(
                i32::try_from(
                    a.checked_add(b)?
                        .checked_add(half)?
                        .checked_mul(i64::from(projection.plot.width()))?
                        .div_euclid(denominator.checked_mul(i64::from(projection.width))?),
                )
                .ok()?,
            )?,
            projection.plot.y().checked_add(
                i32::try_from(
                    b.checked_sub(a)?
                        .checked_add(half)?
                        .checked_mul(i64::from(projection.plot.height()))?
                        .div_euclid(denominator.checked_mul(i64::from(projection.height))?),
                )
                .ok()?,
            )?,
        ))
    };
    let menu_top = i32::try_from(MENU_BAR_HEIGHT).ok()?;
    let corners = [
        project(0_i32, menu_top)?,
        project(800_i32, menu_top)?,
        project(800_i32, 600_i32)?,
        project(0_i32, 600_i32)?,
    ];
    let (low_x, high_x, low_y, high_y) = corners.into_iter().fold(
        (i32::MAX, i32::MIN, i32::MAX, i32::MIN),
        |(left, right, top, bottom), (x, y)| (left.min(x), right.max(x), top.min(y), bottom.max(y)),
    );
    let envelope = Rect::new(
        low_x,
        low_y,
        u32::try_from(high_x.checked_sub(low_x)?.checked_add(1_i32)?).ok()?,
        u32::try_from(high_y.checked_sub(low_y)?.checked_add(1_i32)?).ok()?,
    );
    Some(Footprint {
        projection,
        origin,
        steps: (sx, sy),
        envelope,
    })
}
/// Keeps relevant periodic copies; a full-chart footprint short-circuits tiny worlds.
pub(super) fn instances(projection: Projection, camera: &Camera) -> Vec<Footprint> {
    let mut result = Vec::new();
    for copy in camera.copies() {
        let Some(view) = footprint(projection, &copy)
            .filter(|view| view.envelope.has_intersection(projection.plot))
        else {
            continue;
        };
        let plot = projection.plot;
        if [
            (plot.x(), plot.y()),
            (plot.right().saturating_sub(1_i32), plot.y()),
            (plot.x(), plot.bottom().saturating_sub(1_i32)),
            (
                plot.right().saturating_sub(1_i32),
                plot.bottom().saturating_sub(1_i32),
            ),
        ]
        .into_iter()
        .all(|point| view.contains_point(point))
        {
            return vec![view];
        }
        result.push(view);
    }
    result
}
/// Bounding geometry is diagnostic only; production outlines use the exact union.
#[cfg(test)]
pub(super) fn bounds(projection: Projection, camera: &Camera) -> Option<Rect> {
    Some(footprint(projection, camera)?.envelope)
}

//! Retail-style rectangular map-view bounds in the full-area radar chart.
use super::{Camera, Projection};
use crate::gameplay::ui_model::MENU_BAR_HEIGHT;
use sdl2::rect::Rect;

/* Released ctp2_source/ctp2_code/ui/aui_ctp2/radarmap.cpp::
 * RadarMap::RenderViewRect reads TiledMap::GetMapViewRect and splits supported
 * seams. controlpanel.ldl::RadarWindow.RadarMap owns one complete world chart.
 * RenderViewRect draws horizontal/vertical 0xffff lines around map-view BOUNDS,
 * not a rotated canonical-coordinate footprint. The latest user request aligns
 * radar directions with the main screen: adapt native staggered coordinates to
 * Camera's Cartesian x-y / x+y display axes, shared by terrain/markers/input.
 * In this chart each screen edge remains horizontal/vertical: vertical pan
 * changes only radar Y, horizontal pan only X. A fake outline-only translation
 * would break selected-marker/click agreement. Preserve the full 174x174 plot
 * without aspect-fitting, main-map coordinates/topology and public knowledge;
 * canonical-domain voids are not terrain. This supersedes the earlier upright
 * canonical-X/Y chart, not the source rectangular white navigation indicator.
 * Union periodic rectangular bounds before outlining clipped components. No
 * scaling/art/terrain/discovery changes; all validated products fit i64.
 */
/// One periodic rectangular navigation extent, as in retail `RenderViewRect`.
#[derive(Debug, Clone, Copy,PartialEq,Eq)]
pub(in crate::gameplay::runtime) struct ViewRect {
    /// Shared full-area chart and canonical origin.
    projection: Projection,
    /// Conservative chart bounds enclosing the main map-view corners.
    envelope: Rect,
}
impl ViewRect {
    /// Exact clipped rectangle used by both pixel tests and interval-union outlines.
    pub(in crate::gameplay::runtime) fn clipped_bounds(self)->Option<Rect> {self.projection.plot.intersection(self.envelope)}
    /// Tests clipped rectangular map-view bounds, not per-cell visibility.
    pub(in crate::gameplay::runtime) fn contains_point(self, point: (i32, i32)) -> bool {
        self.projection.plot.contains_point(point) && self.envelope.contains_point(point)
    }
}
/// Projects main-screen corners into chart pixels using exact inverse camera axes.
fn view_rect(projection: Projection, camera: &Camera) -> Option<ViewRect> {
    let origin = camera.tile_click_center_to_screen(projection.minimum);
    let sx = i64::from(camera.tile_width().div_euclid(2_u32));
    let sy = i64::from(camera.tile_height().div_euclid(3_u32));
    let extent = i64::from(projection.width).checked_add(i64::from(projection.height))?;
    let project = |x: i32, y: i32| -> Option<(i32, i32)> {
        let horizontal = i64::from(x).checked_sub(i64::from(origin.0))?
            .checked_add(i64::from(projection.height).checked_mul(sx)?)?;
        let vertical = i64::from(y).checked_sub(i64::from(origin.1))?.checked_add(sy)?;
        Some((
            projection.plot.x().checked_add(i32::try_from(horizontal.checked_mul(i64::from(projection.plot.width()))?.div_euclid(sx.checked_mul(extent)?)).ok()?)?,
            projection.plot.y().checked_add(i32::try_from(vertical.checked_mul(i64::from(projection.plot.height()))?.div_euclid(sy.checked_mul(extent)?)).ok()?)?,
        ))
    };
    let menu_top = i32::try_from(MENU_BAR_HEIGHT).ok()?;
    let corners = [
        project(0_i32, menu_top)?,
        project(crate::gameplay::display::map_signed().0, menu_top)?,
        project(crate::gameplay::display::map_signed().0, crate::gameplay::display::map_signed().1)?,
        project(0_i32, crate::gameplay::display::map_signed().1)?,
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
    Some(ViewRect {
        projection,
        envelope,
    })
}
/// Keeps relevant periodic copies; a full-chart footprint short-circuits tiny worlds.
pub(super) fn instances(projection: Projection, camera: &Camera) -> Vec<ViewRect> {
    let mut result = Vec::new();
    for copy in camera.copies() {
        let Some(view) = view_rect(projection, &copy)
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
/// Exposes the unsplit rectangle for independent shape/pan/zoom regressions.
#[cfg(test)]
pub(super) fn bounds(projection: Projection, camera: &Camera) -> Option<Rect> {
    Some(view_rect(projection, camera)?.envelope)
}

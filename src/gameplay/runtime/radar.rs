//! Full-control camera-aligned world radar and camera-only pointer capture.
use super::{Camera, MovementInputState, cursor, layout};
use crate::gameplay::model::{GameState, MapPoint};
use crate::gameplay::ui_model::InGameUiModel;
use sdl2::event::{Event, WindowEvent};
use sdl2::mouse::MouseButton;
use sdl2::rect::Rect;

/// Retail-style rectangular map-view bounds and supported seam splitting.
pub(super) mod viewport;

/// One complete public domain spanning the unchanged radar control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Projection {
    /// Full map interior, excluding frame artwork and toolbar only.
    plot: Rect,
    /// Lowest public coordinate, never a discovered minimum.
    minimum: MapPoint,
    /// Public domain columns, excluding any storage prefix.
    width: u16,
    /// Public domain rows, excluding any storage prefix.
    height: u16,
}
impl Projection {
    /// Validates complete public extents independently of topology and discovery.
    pub(super) fn new(state: &GameState) -> Option<Self> {
        /* Released ctp2_source/ctp2_code/ui/aui_ctp2/radarmap.cpp::
         * RadarMap::CalculateMetrics divides the entire control width/height by
         * world dimensions; RenderMap/RenderTile and MouseLGrabInside share it.
         * ui/interface/radarwindow.cpp::radarwindow_Initialize resizes the
         * english/uidata/layouts/controlpanel.ldl::RadarWindow.RadarMap interior.
         * Keep the current 174x174 interior/art/scaling: independent full-width
         * and full-height metrics, NOT the former 47:24 aspect-fitted small plot.
         * Latest user request requires down/right pan to move the viewport only
         * down/right. Retail MapToPixel shears native staggered coordinates;
         * server cells are Cartesian, so share Camera's x-y / x+y axes instead.
         * This supersedes the earlier upright canonical-X/Y chart, not the
         * authoritative grid, main-map orientation or hidden knowledge. Both
         * rotated axes span width+height including half-cell edges. Terrain,
         * markers, camera bounds and inverse navigation MUST all share it;
         * moving only the white outline would misrepresent its actual location.
         * Invalid corners outside the canonical parallelogram stay black/miss,
         * never nearest-hidden-cell snapping or invented fill. This is an
         * explicit server-coordinate adaptation, not full retail angular parity.
         */
        let (minimum, width, height) = if let Some(world) = state
            .viewer
            .as_ref()
            .and_then(|viewer| viewer.interface.world.as_ref())
        {
            world.dimensions()?;
            (
                MapPoint::new(
                    u16::try_from(world.min_x).ok()?,
                    u16::try_from(world.min_y).ok()?,
                ),
                u16::try_from(world.width).ok()?,
                u16::try_from(world.height).ok()?,
            )
        } else {
            (MapPoint::new(0_u16, 0_u16), state.width, state.height)
        };
        if width == 0_u16 || height == 0_u16 {
            return None;
        }
        Some(Self {
            plot: layout::radar_map_rect(),
            minimum,
            width,
            height,
        })
    }
    /// Exact logical chart extent used by the retained terrain raster.
    pub(super) const fn plot(self)->Rect {self.plot}

    /// Inverts pixel centers; canonical voids, toolbar/frame/outside all miss.
    pub(super) fn tile_at(self, x: i32, y: i32) -> Option<MapPoint> {
        if !self.plot.contains_point((x, y)) {
            return None;
        }
        let extent = i64::from(self.width).checked_add(i64::from(self.height))?;
        let area = i64::from(self.plot.width()).checked_mul(i64::from(self.plot.height()))?;
        let horizontal = i64::from(x.checked_sub(self.plot.x())?).checked_mul(2_i64)?.checked_add(1_i64)?
            .checked_mul(extent)?.checked_mul(i64::from(self.plot.height()))?;
        let vertical = i64::from(y.checked_sub(self.plot.y())?).checked_mul(2_i64)?.checked_add(1_i64)?
            .checked_mul(extent)?.checked_mul(i64::from(self.plot.width()))?;
        let origin = i64::from(self.height).checked_mul(area)?.checked_mul(2_i64)?;
        let denominator = area.checked_mul(4_i64)?;
        let column = horizontal.checked_add(vertical)?.checked_sub(origin)?.div_euclid(denominator);
        let row = vertical.checked_sub(horizontal)?.checked_add(origin)?.div_euclid(denominator);
        if column < 0_i64 || row < 0_i64 || column >= i64::from(self.width) || row >= i64::from(self.height) { return None; }
        Some(MapPoint::new(
            self.minimum.x.checked_add(u16::try_from(column).ok()?)?,
            self.minimum.y.checked_add(u16::try_from(row).ok()?)?,
        ))
    }
    /// Projects a canonical cell center using the same full-interior mapping.
    pub(super) fn pixel(self, point: MapPoint) -> (i32, i32) {
        let column = i64::from(point.x).saturating_sub(i64::from(self.minimum.x));
        let row = i64::from(point.y).saturating_sub(i64::from(self.minimum.y));
        let extent = i64::from(self.width).saturating_add(i64::from(self.height));
        let horizontal = column.saturating_sub(row).saturating_add(i64::from(self.height));
        let vertical = column.saturating_add(row).saturating_add(1_i64);
        (
            self.plot.x().saturating_add(i32::try_from(horizontal.saturating_mul(i64::from(self.plot.width())).div_euclid(extent)).unwrap_or(0_i32)),
            self.plot.y().saturating_add(i32::try_from(vertical.saturating_mul(i64::from(self.plot.height())).div_euclid(extent)).unwrap_or(0_i32)),
        )
    }
    /// Periodic rectangular map-view bounds clipped to this canonical chart.
    pub(super) fn viewports(self, camera: &Camera) -> Vec<viewport::ViewRect> {
        viewport::instances(self, camera)
    }
    /// Unsplit map-view rectangle used by shape and camera pan/zoom tests.
    #[cfg(test)]
    pub(super) fn viewport(self, camera: &Camera) -> Option<Rect> {
        viewport::bounds(self, camera)
    }
}

/// Cancels capture even when another modal consumer intercepts the event.
pub(super) fn cancel_blocked(
    event: &Event,
    state: &GameState,
    ui: &InGameUiModel,
    input: &mut MovementInputState,
) {
    if cursor::pointer_blocked(state, ui)
        || !state.filters.radar
        || matches!(
            *event,
            Event::Quit { .. }
                | Event::KeyDown { .. }
                | Event::MouseButtonDown {
                    mouse_btn: MouseButton::Right,
                    ..
                }
                | Event::Window {
                    win_event: WindowEvent::FocusLost | WindowEvent::Leave | WindowEvent::Hidden,
                    ..
                }
        )
    {
        input.radar_drag = false;
    }
}

/// Captures only radar-origin left gestures, never a dragged unit from the map.
pub(super) fn consume(
    event: &Event,
    state: &GameState,
    ui: &mut InGameUiModel,
    camera: &mut Camera,
    input: &mut MovementInputState,
) -> bool {
    /* Released RadarMap::MouseLGrabInside checks disabled/interactive/hit bounds,
     * sets TiledMap's view rect and Refresh/InvalidateMap, not a unit order.
     * controlpanel.ldl::RadarWindow.RadarMap owns only the map interior, not the
     * uprb frame/TopBorder buttons. Continuous left drag is the user's explicit
     * extension. Only valid canonical terrain cells acquire drag ownership;
     * canonical voids cannot snap to a hidden cell. Release outside, focus loss
     * and modal ownership still cancel capture; no game orders are emitted.
     */
    if cursor::pointer_blocked(state, ui) || !state.filters.radar {
        return false;
    }
    let position = match *event {
        Event::MouseButtonDown {
            mouse_btn: MouseButton::Left,
            x,
            y,
            ..
        } => {
            input.radar_drag = false;
            if !state.filters.radar || !layout::radar_map_rect().contains_point((x, y)) {
                return false;
            }
            input.cancel_drag();
            input.radar_drag = Projection::new(state)
                .and_then(|projection| projection.tile_at(x, y))
                .is_some();
            Some((x, y))
        }
        Event::MouseMotion {
            x, y, mousestate, ..
        } if input.radar_drag => {
            input.radar_drag = mousestate.left();
            input.cancel_drag();
            mousestate.left().then_some((x, y))
        }
        Event::MouseButtonUp {
            mouse_btn: MouseButton::Left,
            x,
            y,
            ..
        } if input.radar_drag => {
            input.radar_drag = false;
            input.cancel_drag();
            Some((x, y))
        }
        _ => return false,
    };
    ui.hovered_tile = None;
    if let Some((x, y)) = position {
        if let Some(point) = Projection::new(state).and_then(|projection| projection.tile_at(x, y))
        {
            camera.center_on(point);
            camera.constrain(state);
        }
    }
    true
}

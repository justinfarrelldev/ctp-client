//! Full-interior world radar projection and camera-only pointer capture.
use super::{Camera, MovementInputState, cursor, layout};
use crate::gameplay::model::{GameState, MapPoint};
use crate::gameplay::ui_model::InGameUiModel;
use sdl2::event::{Event, WindowEvent};
use sdl2::mouse::MouseButton;
use sdl2::rect::Rect;

/// Retail-style rectangular map-view bounds and supported seam splitting.
pub(super) mod viewport;

/// One complete public domain occupying the entire unchanged radar interior.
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
         * User explicitly requires that whole interior, not the former 47:24
         * aspect-fitted diamond. Keep the current 174x174 interior/art/scaling.
         * Retail MapToPixel shears staggered native coordinates. The server's
         * cells are Cartesian: use canonical X/Y chart axes instead, with the
         * actual isometric camera footprint projected into that chart. This
         * changes the radar chart, NOT main-map orientation or hidden knowledge.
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

    /// Inverts every interior pixel center; only toolbar/frame/outside misses.
    pub(super) fn tile_at(self, x: i32, y: i32) -> Option<MapPoint> {
        if !self.plot.contains_point((x, y)) {
            return None;
        }
        let column = i64::from(x.checked_sub(self.plot.x())?)
            .checked_mul(2_i64)?
            .checked_add(1_i64)?
            .checked_mul(i64::from(self.width))?
            .checked_div(i64::from(self.plot.width()).checked_mul(2_i64)?)?;
        let row = i64::from(y.checked_sub(self.plot.y())?)
            .checked_mul(2_i64)?
            .checked_add(1_i64)?
            .checked_mul(i64::from(self.height))?
            .checked_div(i64::from(self.plot.height()).checked_mul(2_i64)?)?;
        Some(MapPoint::new(
            self.minimum.x.checked_add(u16::try_from(column).ok()?)?,
            self.minimum.y.checked_add(u16::try_from(row).ok()?)?,
        ))
    }
    /// Projects a canonical cell center using the same full-interior mapping.
    pub(super) fn pixel(self, point: MapPoint) -> (i32, i32) {
        let axis = |coordinate: u16, minimum: u16, extent: u16, pixels: u32, origin: i32| {
            let numerator = i64::from(coordinate)
                .saturating_sub(i64::from(minimum))
                .saturating_mul(2_i64)
                .saturating_add(1_i64)
                .saturating_mul(i64::from(pixels));
            origin.saturating_add(
                i32::try_from(numerator.div_euclid(i64::from(extent).saturating_mul(2_i64)))
                    .unwrap_or(0_i32),
            )
        };
        (
            axis(
                point.x,
                self.minimum.x,
                self.width,
                self.plot.width(),
                self.plot.x(),
            ),
            axis(
                point.y,
                self.minimum.y,
                self.height,
                self.plot.height(),
                self.plot.y(),
            ),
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
     * extension. Every interior pixel now belongs to the complete public chart;
     * release outside, focus loss and modal ownership still cancel capture.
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

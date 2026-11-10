//! Released staggered full-rectangle radar and camera-only pointer capture.
use super::{Camera, MovementInputState, cursor, layout};
use crate::gameplay::model::{GameState, MapPoint};
use crate::gameplay::ui_model::InGameUiModel;
use sdl2::event::{Event, WindowEvent};
use sdl2::mouse::MouseButton;
use sdl2::rect::Rect;

/// Retail-style rectangular map-view bounds and supported seam splitting.
pub(super) mod viewport;
/// Shared source switch art, hit rectangles and minimized position.
pub(in crate::gameplay::runtime) mod options;
/// Bounded original nearest/bilinear source sampling.
pub(in crate::gameplay::runtime) mod sampling;
/// Sanitized actually drawn contacts/known-owner borders.
pub(in crate::gameplay::runtime) mod content;
/// Native/accessibility source switch regression.
#[cfg(test)]
mod option_tests;
/// Independent literal source phase/channel and safe-boundary oracles.
#[cfg(test)]
mod sampling_tests;
/// Native source contact/owner/known-memory layer evidence.
#[cfg(test)]
mod content_tests;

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
    /// Physical seam permissions, separate from staggered row-layout modulo.
    wrap:(bool,bool),
}
impl Projection {
    /// Validates complete public extents independently of topology and discovery.
    pub(super) fn new(state: &GameState) -> Option<Self> {
        /* Released ctp2_source/ctp2_code/ui/aui_ctp2/radarmap.cpp::
         * CalculateMetrics/RenderTile/RenderNormalTile/RenderSpecialTile paint a
         *2*worldWidth by worldHeight temporary raster: x+floor(y/2), odd-row
         * half-cell shift, last odd cell split at both horizontal edges. Resize
         * fills controlpanel.ldl::RadarWindow.RadarMap, not a rotated diamond
         * with void corners. Preserve current174x174 interior/UI scale; restore
         * the actual source row layout, shared by terrain/markers/inverse input.
         * This supersedes November6's camera-axis-aligned approximation. Server
         * Cartesian canonical IDs/main rendering/topology stay unchanged; this
         * modulo rearranges chart rows, NEVER grants physical world wrapping.
         * Full derivation/variant/privacy boundaries: CTP2-minimap-fully-explained.md.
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
            wrap:crate::gameplay::model::topology::Topology::from_state(state).map_or((false,false),crate::gameplay::model::topology::Topology::wraps),
        })
    }
    /// Exact logical chart extent used by the retained terrain raster.
    pub(super) const fn plot(self)->Rect {self.plot}

    /// Invert the source half-column raster; only toolbar/frame/outside miss.
    pub(super) fn tile_at(self, x: i32, y: i32) -> Option<MapPoint> {
        if !self.plot.contains_point((x, y)) {
            return None;
        }
        /* Released ui/aui_utils/primitives.cpp::primitives_Scale16 starts
         * unfiltered src_x/src_y at sRect.left/top=0 (RadarMap::RenderMap's
         * full2W x H temporary surface), with no destination half-pixel bias.
         * Keep hit inversion on that actual raster; rounding a marker into its
         * painted cell below is a bounded integer-address correction, not UI
         * scaling or a camera/server-coordinate change.
         */
        let half_column=i64::from(x.checked_sub(self.plot.x())?).checked_mul(2_i64)?.checked_mul(i64::from(self.width))?.checked_div(i64::from(self.plot.width()))?;
        let row=i64::from(y.checked_sub(self.plot.y())?).checked_mul(i64::from(self.height))?.checked_div(i64::from(self.plot.height()))?;
        let column=half_column.checked_sub(row)?.div_euclid(2_i64).rem_euclid(i64::from(self.width));
        Some(MapPoint::new(
            self.minimum.x.checked_add(u16::try_from(column).ok()?)?,
            self.minimum.y.checked_add(u16::try_from(row).ok()?)?,
        ))
    }
    /// Projects a canonical cell center using the same full-interior mapping.
    pub(super) fn pixel(self, point: MapPoint) -> (i32, i32) {
        let column = i64::from(point.x).saturating_sub(i64::from(self.minimum.x));
        let row = i64::from(point.y).saturating_sub(i64::from(self.minimum.y));
        let horizontal=column.saturating_mul(2_i64).saturating_add(row).saturating_add(1_i64).rem_euclid(i64::from(self.width).saturating_mul(2_i64));
        let vertical=row.saturating_mul(2_i64).saturating_add(1_i64);
        let denominator=i64::from(self.width).saturating_mul(2_i64);let mut x=horizontal.saturating_mul(i64::from(self.plot.width())).div_euclid(denominator);
        let mut y=vertical.saturating_mul(i64::from(self.plot.height())).div_euclid(i64::from(self.height).saturating_mul(2_i64));
        if i64::from(self.width)<=i64::from(self.plot.width())&&horizontal>0_i64 {let first=horizontal.saturating_sub(1_i64).saturating_mul(i64::from(self.plot.width())).saturating_add(denominator.saturating_sub(1_i64)).div_euclid(denominator);x=x.max(first);}
        if i64::from(self.height)<=i64::from(self.plot.height())&&row>=0_i64 {let first=row.saturating_mul(i64::from(self.plot.height())).saturating_add(i64::from(self.height).saturating_sub(1_i64)).div_euclid(i64::from(self.height));y=y.max(first);}
        (self.plot.x().saturating_add(i32::try_from(x).unwrap_or(0_i32)),self.plot.y().saturating_add(i32::try_from(y).unwrap_or(0_i32)))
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
    ui: &mut InGameUiModel,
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
        input.radar_drag = false;input.radar_switch=None;ui.radar_pressed=None;
    } else if state.filters.radar_options.minimized {input.radar_drag=false;}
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
     * extension. Every interior pixel maps to one public canonical cell;
     * navigating unknown black cells does not discover them. Outside/focus loss
     * and modal ownership still cancel capture; no game orders are emitted.
     */
    if cursor::pointer_blocked(state, ui) || !state.filters.radar || state.filters.radar_options.minimized {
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

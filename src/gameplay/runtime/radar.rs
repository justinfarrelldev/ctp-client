//! Camera-oriented whole-world radar geometry and camera-only pointer capture.

use super::{Camera, MovementInputState, cursor, layout};
use crate::gameplay::model::{GameState, MapPoint};
use crate::gameplay::ui_model::InGameUiModel;
use sdl2::event::{Event, WindowEvent};
use sdl2::mouse::MouseButton;
use sdl2::rect::Rect;

/// One public fundamental domain, projected with the camera's isometric axes.
#[derive(Debug, Clone, Copy)]
pub(super) struct Projection {
    /// Aspect-preserving plot inside the unchanged radar control.
    plot: Rect,
    /// Lowest public coordinate, not the lowest discovered coordinate.
    minimum: MapPoint,
    /// Public columns in the domain.
    width: u16,
    /// Public rows in the domain.
    height: u16,
}

impl Projection {
    /// Accepts all wrap combinations without shrinking to explored cells.
    pub(super) fn new(state: &GameState) -> Option<Self> {
        /* ctp2_source/ctp2_code/ui/aui_ctp2/radarmap.cpp::CalculateMetrics/RenderTile and
         * ui/interface/radarwindow.cpp::radarwindow_Initialize obtain whole-world
         * dimensions; english/uidata/layouts/controlpanel.ldl::RadarWindow.RadarMap
         * is resized inside uprb* borders. Retain the client's 174px control and
         * two-row toolbar (scaling/installation variants remain deferred).
         * User-requested difference: retail MapToPixel shears its staggered map;
         * this server uses Cartesian cells. Use Camera's x-y/x+y axes and 47:24
         * ground aspect, not retail's incompatible coordinate formula. Flat,
         * Earth and Donut show one complete public fundamental domain; wrap
         * flags never crop terrain or authorize hidden-cell retrieval. Source:
         * server internal/gameplay/visibility/metadata.go::worldProjection.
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
        let rect = layout::radar_map_rect();
        let step_x = u32::try_from(super::view::TILE_STEP_X).ok()?;
        let step_y = u32::try_from(super::view::TILE_STEP_Y).ok()?;
        let (plot_width, plot_height) =
            if rect.width().saturating_mul(step_y) <= rect.height().saturating_mul(step_x) {
                (
                    rect.width(),
                    rect.width()
                        .saturating_mul(step_y)
                        .checked_div(step_x)?
                        .max(1_u32),
                )
            } else {
                (
                    rect.height()
                        .saturating_mul(step_x)
                        .checked_div(step_y)?
                        .max(1_u32),
                    rect.height(),
                )
            };
        Some(Self {
            plot: Rect::new(
                rect.x().checked_add(
                    i32::try_from(rect.width().saturating_sub(plot_width).div_euclid(2_u32))
                        .ok()?,
                )?,
                rect.y().checked_add(
                    i32::try_from(rect.height().saturating_sub(plot_height).div_euclid(2_u32))
                        .ok()?,
                )?,
                plot_width,
                plot_height,
            ),
            minimum,
            width,
            height,
        })
    }

    /// Inverts pixel centers to exact public cells; blank diamond corners miss.
    pub(super) fn tile_at(self, x: i32, y: i32) -> Option<MapPoint> {
        if !self.plot.contains_point((x, y)) {
            return None;
        }
        let pixel_x = i64::from(x.checked_sub(self.plot.x())?)
            .checked_mul(2_i64)?
            .checked_add(1_i64)?;
        let pixel_y = i64::from(y.checked_sub(self.plot.y())?)
            .checked_mul(2_i64)?
            .checked_add(1_i64)?;
        let plot_width = i64::from(self.plot.width());
        let plot_height = i64::from(self.plot.height());
        let span = i64::from(self.width).checked_add(i64::from(self.height))?;
        // u16 extents and the fixed 174px plot fit comfortably in i64.
        let horizontal = pixel_x
            .saturating_mul(span)
            .saturating_mul(plot_height)
            .saturating_sub(
                2_i64
                    .saturating_mul(i64::from(self.height))
                    .saturating_mul(plot_width)
                    .saturating_mul(plot_height),
            );
        let vertical = pixel_y.saturating_mul(span).saturating_mul(plot_width);
        let denominator = 4_i64.saturating_mul(plot_width).saturating_mul(plot_height);
        let column = vertical.saturating_add(horizontal).div_euclid(denominator);
        let row = vertical.saturating_sub(horizontal).div_euclid(denominator);
        if column < 0_i64
            || row < 0_i64
            || column >= i64::from(self.width)
            || row >= i64::from(self.height)
        {
            return None;
        }
        Some(MapPoint::new(
            self.minimum.x.checked_add(u16::try_from(column).ok()?)?,
            self.minimum.y.checked_add(u16::try_from(row).ok()?)?,
        ))
    }

    /// Projects a public cell center in the same orientation as Camera.
    pub(super) fn pixel(self, point: MapPoint) -> (i32, i32) {
        let column = i64::from(point.x).saturating_sub(i64::from(self.minimum.x));
        let row = i64::from(point.y).saturating_sub(i64::from(self.minimum.y));
        let span = i64::from(self.width).saturating_add(i64::from(self.height));
        let horizontal = column
            .saturating_sub(row)
            .saturating_add(i64::from(self.height))
            .saturating_mul(i64::from(self.plot.width()))
            .div_euclid(span);
        let vertical = column
            .saturating_add(row)
            .saturating_add(1_i64)
            .saturating_mul(i64::from(self.plot.height()))
            .div_euclid(span);
        (
            self.plot
                .x()
                .saturating_add(i32::try_from(horizontal).unwrap_or(0_i32)),
            self.plot
                .y()
                .saturating_add(i32::try_from(vertical).unwrap_or(0_i32)),
        )
    }

    /// Projects all wrapped viewport instances into one canonical radar domain.
    pub(super) fn viewports(self, camera: &Camera) -> Vec<Rect> {
        camera.copies().into_iter().filter_map(|instance| self.viewport(&instance)).collect()
    }

    /// Projects the real viewport, independent of selection and camera zoom.
    pub(super) fn viewport(self, camera: &Camera) -> Option<Rect> {
        /* RadarMap::RenderViewRect reads TiledMap::GetMapViewRect rather than
         * the selected unit. Project our actual 800x600 camera (menu excluded)
         * into the same plot; clip its outline to the radar, never to selection.
         * Each periodic camera instance projects back into this one canonical
         * domain. viewports supplies every seam fragment; terrain remains one
         * viewer-safe domain, not independently repeated/discovered geography.
         */
        let origin = camera.tile_click_center_to_screen(self.minimum);
        let step_x = i64::from(camera.tile_width().div_euclid(2_u32));
        let step_y = i64::from(camera.tile_height().div_euclid(3_u32));
        let span = i64::from(self.width).saturating_add(i64::from(self.height));
        let project = |x: i32, y: i32| -> Option<(i32, i32)> {
            let horizontal = i64::from(x)
                .saturating_sub(i64::from(origin.0))
                .saturating_add(i64::from(self.height).saturating_mul(step_x));
            let vertical = i64::from(y)
                .saturating_sub(i64::from(origin.1))
                .saturating_add(step_y);
            Some((
                self.plot.x().checked_add(
                    i32::try_from(
                        horizontal
                            .saturating_mul(i64::from(self.plot.width()))
                            .div_euclid(span.saturating_mul(step_x)),
                    )
                    .ok()?,
                )?,
                self.plot.y().checked_add(
                    i32::try_from(
                        vertical
                            .saturating_mul(i64::from(self.plot.height()))
                            .div_euclid(span.saturating_mul(step_y)),
                    )
                    .ok()?,
                )?,
            ))
        };
        let top = project(
            0_i32,
            i32::try_from(crate::gameplay::ui_model::MENU_BAR_HEIGHT).ok()?,
        )?;
        let bottom = project(
            i32::try_from(super::DEFAULT_WINDOW_WIDTH).ok()?,
            i32::try_from(super::DEFAULT_WINDOW_HEIGHT).ok()?,
        )?;
        Some(Rect::new(
            top.0,
            top.1,
            u32::try_from(bottom.0.checked_sub(top.0)?.max(1_i32)).ok()?,
            u32::try_from(bottom.1.checked_sub(top.1)?.max(1_i32)).ok()?,
        ))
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
     * extension (retail overrides grab only; inherited aui_Control drag does not
     * recenter). Release anywhere, focus loss and modal ownership cancel capture;
     * outside/letterboxed diamond pixels do not select a nearest hidden cell.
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

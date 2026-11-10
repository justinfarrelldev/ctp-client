//! Gameplay camera and coordinate conversion helpers.

use super::super::model::{GameState, MapPoint};
use super::super::ui_model::MENU_BAR_HEIGHT;
use crate::gameplay::model::topology::Topology;
/// Periodic camera copies and viewport-bounded signed tile enumeration.
mod wrapped;
/// Original terrain image width in screen pixels.
pub(super) const TILE_WIDTH: i32 = 94;
/// Original terrain image height in screen pixels, including headroom.
pub(super) const TILE_HEIGHT: i32 = 72;
/// Horizontal step between adjacent isometric tiles.
pub(super) const TILE_STEP_X: i32 = 47;
/// Vertical step between adjacent isometric tiles.
pub(super) const TILE_STEP_Y: i32 = 24;
/* Released gfx/tilesys/tiledmap.cpp::TiledMap::{CalculateMetrics,
 * RecalculateViewRect,CalculateZoomViewRectangle} uses the current
 * map view, independent of native controlpanel.ldl overlay sizes. Preserve
 * existing zoom/Cartesian projection and source24px top-menu exclusion while
 * allowing the map/camera to occupy the user-requested full gameplay surface.
 */
/// Current viewport center, retaining the original reference-frame convention.
fn view_center() -> (i32,i32) {
    let (width,height)=crate::gameplay::display::map_signed();
    (width.div_euclid(2_i32),height.saturating_sub(i32::try_from(MENU_BAR_HEIGHT).unwrap_or(24_i32)).div_euclid(2_i32))
}

/// Iterates each map cell once in back-to-front isometric screen-depth order.
pub(super) fn painter_order(width: u16, height: u16) -> impl Iterator<Item = MapPoint> {
    let depths = if width == 0 || height == 0 { 0 } else { u32::from(width).saturating_add(u32::from(height)).saturating_sub(1) };
    (0_u32..depths).flat_map(move |depth| {
        painter_columns(width, height, depth).filter_map(move |x| {
            let y = depth
                .checked_sub(u32::from(x))
                .and_then(|value| u16::try_from(value).ok())
                .filter(|value| *value < height)?;
            Some(MapPoint::new(x, y))
        })
    })
}

/// Candidate columns for one isometric depth, preserving ascending canonical X.
fn painter_columns(width: u16, height: u16, depth: u32) -> core::ops::Range<u16> {
    /* Released gfx/tilesys/tiledmap.cpp::TiledMap::RepaintTiles bounds source
     * rows/columns before CalculateWrap. This client's existing Cartesian painter
     * depth is x+y, not retail's staggered-coordinate row. Preserve that exact
     * depth/X order, merely restrict 0 <= depth-x < height and 0 <= x < width.
     * No source art, fog, wrap ownership, LDL/control or scaling changes.
     */
    if height == 0 {
        return 0..0;
    }
    let low = depth.saturating_sub(u32::from(height.saturating_sub(1))).min(u32::from(width));
    let high = depth.saturating_add(1).min(u32::from(width));
    u16::try_from(low).unwrap_or(width)..u16::try_from(high).unwrap_or(width)
}

#[cfg(test)]
mod painter_work_tests;

/// Converts a signed coordinate pair into a map point.
fn map_point_from_signed(x: i32, y: i32) -> Option<MapPoint> {
    if x < 0_i32 || y < 0_i32 {
        return None;
    }
    Some(MapPoint::new(
        u16::try_from(x).ok()?,
        u16::try_from(y).ok()?,
    ))
}

/// Divides with rounding to the nearest integer.
fn rounded_div(numerator: i32, denominator: i32) -> Option<i32> {
    if denominator == 0_i32 {
        return None;
    }
    let half = denominator.unsigned_abs().checked_div(2_u32)?;
    let adjusted = if numerator >= 0_i32 {
        numerator.checked_add(i32::try_from(half).ok()?)?
    } else {
        numerator.checked_sub(i32::try_from(half).ok()?)?
    };
    adjusted.checked_div(denominator)
}

/// Camera state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Camera {
    /// Screen-space X offset applied after isometric conversion.
    offset_x: i32,
    /// Screen-space Y offset applied after isometric conversion.
    offset_y: i32,
    /// Integer zoom factor.
    zoom: i32,
    /// Public domain used for canonical picks and periodic display instances.
    topology: Option<Topology>,
}

impl Camera {
    /// Creates an identity-like camera for geometry-only tests.
    #[cfg(test)]
    pub(super) const fn for_test_identity() -> Self {
        Self {
            offset_x: 0,
            offset_y: 0,
            zoom: 1,
            topology: None,
        }
    }

    /// Creates a camera centered around the selected unit.
    pub(super) fn centered_on_selected(state: &GameState) -> Self {
        let selected = state
            .selected_unit()
            .map_or(MapPoint::new(0, 0), |unit| unit.position);
        let zoom = 1_i32;
        let base_x = i32::from(selected.x)
            .saturating_sub(i32::from(selected.y))
            .saturating_mul(TILE_STEP_X.saturating_mul(zoom));
        let base_y = i32::from(selected.x)
            .saturating_add(i32::from(selected.y))
            .saturating_mul(TILE_STEP_Y.saturating_mul(zoom));
        let menu_height = i32::try_from(MENU_BAR_HEIGHT).map_or(24_i32, |value| value);
        Self {
            offset_x: view_center().0
                .saturating_sub(base_x)
                .saturating_sub(47_i32.saturating_mul(zoom)),
            offset_y: view_center().1
                .saturating_sub(menu_height)
                .saturating_sub(base_y)
                .saturating_sub(36_i32.saturating_mul(zoom)),
            zoom,
            topology: Topology::from_state(state),
        }
    }

    /// Centers a legally known eye/location without changing zoom or game state.
    pub(super) fn center_on(&mut self, point: MapPoint) {
        let (x, y) = self.tile_click_center_to_screen(point);
        self.pan_pixels(
            x.saturating_sub(view_center().0),
            y.saturating_sub(view_center().1),
        );
    }

    /// Keeps bounded axes inside the world and rebases enabled periodic axes.
    pub(super) fn constrain(&mut self, state: &GameState) {
        wrapped::constrain(self, state);
    }

    /// Enumerates periodic domains intersecting the viewport.
    pub(super) fn copies(self) -> Vec<Self> {
        wrapped::copies(self)
    }

    /// Enumerates canonical terrain instances in global screen-depth order.
    pub(super) fn visible_tiles(self, state: &GameState) -> Vec<(MapPoint, Self)> {
        wrapped::visible_tiles(self, state)
    }

    /// Same conservative inverse-screen tile bounds used by terrain, for indexed route legs.
    pub(super) fn visible_grid_bounds(self)->(i32,i32,i32,i32) {wrapped::visible_bounds(self)}

    /// Shortest projected canonical leg, without terrain/traversal assumptions.
    pub(super) fn leg_delta(self, from: MapPoint, to: MapPoint) -> (i32, i32) {
        wrapped::leg_delta(self, from, to)
    }

    /// Projects one signed display coordinate before canonical normalization.
    fn signed_to_screen(self, x: i32, y: i32) -> (i32, i32) {
        wrapped::signed_to_screen(self, x, y)
    }

    /// Converts tile to screen coordinates.
    pub(super) fn tile_to_screen(self, point: MapPoint) -> (i32, i32) {
        self.signed_to_screen(i32::from(point.x), i32::from(point.y))
    }

    /// Converts tile to the source ground-diamond center, shared by paths and input.
    pub(super) fn tile_click_center_to_screen(self, point: MapPoint) -> (i32, i32) {
        let (screen_x, screen_y) = self.tile_to_screen(point);
        (
            screen_x.saturating_add(TILE_STEP_X.saturating_mul(self.zoom)),
            screen_y.saturating_add(
                TILE_HEIGHT
                    .saturating_sub(TILE_STEP_Y)
                    .saturating_mul(self.zoom),
            ),
        )
    }

    /// Converts tile to a representative visible CTP2 unit-body click point.
    #[cfg(test)]
    pub(super) fn tile_unit_body_to_screen(self, point: MapPoint) -> (i32, i32) {
        let (screen_x, screen_y) = self.tile_to_screen(point);
        (
            screen_x.saturating_add(
                TILE_WIDTH
                    .checked_div(2_i32)
                    .unwrap_or(0_i32)
                    .saturating_mul(self.zoom),
            ),
            screen_y.saturating_add(
                TILE_HEIGHT
                    .checked_div(2_i32)
                    .unwrap_or(0_i32)
                    .saturating_mul(self.zoom),
            ),
        )
    }

    /* Released ctp2_source/ctp2_code/gfx/tilesys/tiledmap.cpp::
     * TiledMap::MousePointToTilePos tests the ground mask then normalizes enabled
     * seams, rejecting bounded-axis overflow. Match that contract with signed
     * diamond candidates in the server Cartesian grid. Canonicalize only after
     * testing the displayed copy; a negative copy must not alias tile(0,0) via
     * the legacy grid-origin fallback. Source terrain is not an LDL control;
     * existing tile dimensions, headroom and integer zoom remain unchanged.
     */
    /// Converts screen coordinates to a canonical tile on the displayed instance.
    pub(super) fn screen_to_tile(self, x: i32, y: i32) -> Option<MapPoint> {
        let (x,y)=crate::gameplay::display::map_point(x,y);
        let diamond = self.screen_to_tile_from_visible_diamond(x, y);
        if self.topology.is_some() {
            diamond
        } else {
            diamond.or_else(|| self.screen_to_tile_from_grid_origin(x, y))
        }
    }

    /// Converts visible CTP2 tile-diamond pixels to a tile.
    fn screen_to_tile_from_visible_diamond(self, x: i32, y: i32) -> Option<MapPoint> {
        let step_x = TILE_STEP_X.checked_mul(self.zoom)?;
        let step_y = TILE_STEP_Y.checked_mul(self.zoom)?;
        if step_x == 0_i32 || step_y == 0_i32 {
            return None;
        }
        let menu_height = i32::try_from(MENU_BAR_HEIGHT).ok()?;
        let half_width = TILE_STEP_X.checked_mul(self.zoom)?;
        let ground_center_y = TILE_HEIGHT
            .saturating_sub(TILE_STEP_Y)
            .checked_mul(self.zoom)?;
        let world_x = x.saturating_sub(self.offset_x).saturating_sub(half_width);
        let world_y = y
            .saturating_sub(menu_height)
            .saturating_sub(self.offset_y)
            .saturating_sub(ground_center_y);
        let diagonal_a = rounded_div(world_y, step_y)?;
        let diagonal_b = rounded_div(world_x, step_x)?;
        let estimated_x = diagonal_a.saturating_add(diagonal_b).div_euclid(2_i32);
        let estimated_y = diagonal_a.saturating_sub(diagonal_b).div_euclid(2_i32);
        self.nearest_visible_diamond_tile(x, y, estimated_x, estimated_y)
    }

    /// Converts legacy grid-origin coordinates to a tile for non-diamond callers.
    fn screen_to_tile_from_grid_origin(self, x: i32, y: i32) -> Option<MapPoint> {
        let step_x = TILE_STEP_X.checked_mul(self.zoom)?;
        let step_y = TILE_STEP_Y.checked_mul(self.zoom)?;
        if step_x == 0_i32 || step_y == 0_i32 {
            return None;
        }
        let menu_height = i32::try_from(MENU_BAR_HEIGHT).ok()?;
        let world_x = x.saturating_sub(self.offset_x);
        let world_y = y.saturating_sub(menu_height).saturating_sub(self.offset_y);
        let diagonal_a = world_y.checked_div(step_y)?;
        let diagonal_b = world_x.checked_div(step_x)?;
        map_point_from_signed(
            diagonal_a.saturating_add(diagonal_b).checked_div(2)?,
            diagonal_a.saturating_sub(diagonal_b).checked_div(2)?,
        )
    }

    /// Returns the nearest visible diamond tile around an estimated coordinate.
    fn nearest_visible_diamond_tile(
        self,
        x: i32,
        y: i32,
        estimated_x: i32,
        estimated_y: i32,
    ) -> Option<MapPoint> {
        let mut best: Option<(i32, MapPoint)> = None;
        for candidate_y in estimated_y.saturating_sub(2_i32)..=estimated_y.saturating_add(2_i32) {
            for candidate_x in estimated_x.saturating_sub(2_i32)..=estimated_x.saturating_add(2_i32)
            {
                let point = self.topology.map_or_else(
                    || map_point_from_signed(candidate_x, candidate_y),
                    |topology| topology.normalize(candidate_x, candidate_y),
                );
                let Some(point) = point else {
                    continue;
                };
                let Some(score) = self.visible_diamond_score(x, y, (candidate_x, candidate_y)) else {
                    continue;
                };
                if best.is_none_or(|(best_score, _point)| score < best_score) {
                    best = Some((score, point));
                }
            }
        }
        best.map(|(_score, point)| point)
    }

    /// Returns an inside-diamond score for a candidate tile.
    fn visible_diamond_score(self, x: i32, y: i32, point: (i32, i32)) -> Option<i32> {
        let (screen_x, screen_y) = self.signed_to_screen(point.0, point.1);
        let half_width = TILE_STEP_X.checked_mul(self.zoom)?;
        let half_height = TILE_STEP_Y.checked_mul(self.zoom)?;
        let center_x = screen_x.saturating_add(half_width);
        let center_y = screen_y.saturating_add(
            TILE_HEIGHT
                .saturating_sub(TILE_STEP_Y)
                .checked_mul(self.zoom)?,
        );
        let dx = x.saturating_sub(center_x).unsigned_abs();
        let dy = y.saturating_sub(center_y).unsigned_abs();
        let width = u32::try_from(half_width.max(1_i32)).ok()?;
        let height = u32::try_from(half_height.max(1_i32)).ok()?;
        let normalized = dx
            .saturating_mul(height)
            .saturating_add(dy.saturating_mul(width));
        let limit = width.saturating_mul(height);
        if normalized > limit {
            return None;
        }
        i32::try_from(normalized).ok()
    }

    /// Translation-free public rendering domain for world-aligned chunk identity.
    pub(super) const fn render_domain(self)->Self {Self {offset_x:0_i32,offset_y:0_i32,..self}}
    /// Current tile texture width.
    pub(super) fn tile_width(self) -> u32 {
        u32::try_from(TILE_WIDTH.saturating_mul(self.zoom)).map_or(1, |value| value)
    }

    /// Current tile texture height.
    pub(super) fn tile_height(self) -> u32 {
        u32::try_from(TILE_HEIGHT.saturating_mul(self.zoom)).map_or(1, |value| value)
    }

    /// Pans the viewport in screen pixels without changing its zoom or selection.
    pub(super) const fn pan_pixels(&mut self, dx: i32, dy: i32) {
        self.offset_x = self.offset_x.saturating_sub(dx);
        self.offset_y = self.offset_y.saturating_sub(dy);
    }

    /* Released ctp2_source/ctp2_code/gfx/tilesys/tiledmap.cpp::
     * ZoomIn/ZoomOut -> ZoomUpdate retains mapViewCenter before recalculating
     * metrics; controlpanelwindow.cpp::ContextMenuCallback menu Zoom entries
     * call those methods. Preserve current1..3 integer zoom, source94x72 tile
     * geometry and all UI scaling. Requested wheel extension anchors an exact
     * native map pixel under the cursor; menu/buttons use screen center.
     * The fixed24px top-menu translation is outside world scaling. Rebase only
     * presentation offsets, never canonical coordinates, quotes or journeys.
     */
    /// Zooms in around screen center, as menu/button navigation requires.
    pub(super) fn zoom_in(&mut self) {self.zoom_around(true,None);}

    /// Zooms out around screen center without shifting the map origin.
    pub(super) fn zoom_out(&mut self) {self.zoom_around(false,None);}

    /// Keeps the world pixel under a native map anchor fixed to integer precision.
    pub(super) fn zoom_around(&mut self,increase:bool,anchor:Option<(i32,i32)>) {
        let next=if increase {self.zoom.saturating_add(1_i32).min(3_i32)}else{self.zoom.saturating_sub(1_i32).max(1_i32)};
        if next==self.zoom {return;}
        let (width,height)=crate::gameplay::display::map_signed();
        let anchor=anchor.unwrap_or_else(||(width.div_euclid(2_i32),height.div_euclid(2_i32)));
        let menu=i32::try_from(MENU_BAR_HEIGHT).unwrap_or(24_i32);
        self.offset_x=zoom_offset(self.offset_x,anchor.0,self.zoom,next);
        self.offset_y=zoom_offset(self.offset_y,anchor.1.saturating_sub(menu),self.zoom,next);
        self.zoom=next;
    }
}

/// Wide checked affine rebase; valid1..3 zoom never wraps extreme pan offsets.
fn zoom_offset(offset:i32,anchor:i32,old:i32,new:i32)->i32 {
    let relative=i64::from(anchor).saturating_sub(i64::from(offset));
    let scaled=relative.saturating_mul(i64::from(new)).checked_div(i64::from(old)).unwrap_or(relative);
    let result=i64::from(anchor).saturating_sub(scaled);
    i32::try_from(result).unwrap_or(if result<0_i64 {i32::MIN}else{i32::MAX})
}

#[cfg(test)]
mod tests {
    use super::{Camera, TILE_HEIGHT, TILE_STEP_X, TILE_STEP_Y, TILE_WIDTH};
    use crate::gameplay::assets::tile::{
        TILE_GRID_HEIGHT, TILE_PIXEL_HEADROOM, TILE_PIXEL_HEIGHT, TILE_PIXEL_WIDTH,
    };
    use crate::gameplay::model::GameState;

    /// Button zoom preserves the exact world pixel at the center, not map origin.
    #[test]
    fn camera_button_zoom_preserves_screen_center_and_limits() {
        let _scope=crate::gameplay::display::Scope::new((800_u32,600_u32));
        let point=crate::gameplay::model::MapPoint::new(7_u16,5_u16);
        let mut camera=Camera::for_test_identity();
        let start=camera.tile_click_center_to_screen(point);
        camera.pan_pixels(start.0.saturating_sub(400_i32),start.1.saturating_sub(300_i32));
        for _ in 0_u8..4_u8 {
            camera.zoom_in();
            assert_eq!(camera.tile_click_center_to_screen(point),(400_i32,300_i32),"center survives zoom in/cap");
        }
        for _ in 0_u8..4_u8 {
            camera.zoom_out();
            assert_eq!(camera.tile_click_center_to_screen(point),(400_i32,300_i32),"center survives zoom out/cap");
        }
    }

    /// Wheel consumes its native cursor coordinates even without prior motion.
    #[test]
    fn native_wheel_zoom_anchors_cursor_independently_of_ui_scale_and_pan() {
        for percent in [100_u16,175_u16,200_u16] {
            let _scope=crate::gameplay::display::Scope::new((1600_u32,1200_u32));
            let mut state=GameState::new(96_u16,80_u16,1_u8,42_u64);state.popups.clear();
            let original=state.clone();
            let mut ui=crate::gameplay::ui_model::InGameUiModel::default();
            ui.management.ui_scale=crate::config::ctp2_options::ui_scale::UiScale::from_percent(percent).expect("existing scale");
            let mut input=crate::gameplay::runtime::MovementInputState::default();
            let mut camera=Camera::for_test_identity();let point=crate::gameplay::model::MapPoint::new(11_u16,7_u16);
            let anchor=(310_i32,210_i32);let start=camera.tile_click_center_to_screen(point);
            camera.pan_pixels(start.0.saturating_sub(anchor.0),start.1.saturating_sub(anchor.1));
            for delta in [1_i32,1_i32,-1_i32,-1_i32] {
                let event=sdl2::event::Event::MouseWheel {timestamp:0_u32,window_id:0_u32,which:0_u32,x:0_i32,y:delta,direction:sdl2::mouse::MouseWheelDirection::Normal,precise_x:0.0_f32,precise_y:0.0_f32,mouse_x:anchor.0,mouse_y:anchor.1};
                crate::gameplay::runtime::handle_event(&event,&mut state,&mut ui,&mut camera,&mut input,None);
                assert_eq!(camera.tile_click_center_to_screen(point),anchor,"cursor anchor with UI{percent} delta{delta}");
                assert_eq!(state,original,"zoom changes no game rules/selection");
            }
        }
    }

    #[test]
    fn tile_constants_match_ctp2_source_dimensions() {
        assert_eq!(
            TILE_WIDTH,
            i32::from(TILE_PIXEL_WIDTH),
            "tile width should match tileset.h"
        );
        assert_eq!(
            TILE_HEIGHT,
            i32::from(TILE_GRID_HEIGHT),
            "tile grid height should include original headroom"
        );
        assert_eq!(
            TILE_STEP_X,
            i32::from(TILE_PIXEL_WIDTH)
                .checked_div(2_i32)
                .unwrap_or(0_i32),
            "horizontal step should be half the original tile width"
        );
        assert_eq!(
            TILE_STEP_Y,
            i32::from(TILE_PIXEL_HEIGHT)
                .checked_div(2_i32)
                .unwrap_or(0_i32),
            "vertical step should be half the original terrain diamond height"
        );
        assert_eq!(
            TILE_PIXEL_HEADROOM, 24_u16,
            "source headroom should remain 24px"
        );
    }

    #[test]
    fn camera_round_trips_visible_tile_pixels_at_native_zoom() {
        let state = GameState::new(24, 18, 1, 88);
        let selected = state
            .selected_unit()
            .expect("selected unit should exist")
            .position;
        let camera = Camera::centered_on_selected(&state);
        let (screen_x, screen_y) = camera.tile_to_screen(selected);
        let (center_x, center_y) = camera.tile_click_center_to_screen(selected);

        assert_eq!(
            camera.screen_to_tile(center_x, center_y),
            Some(selected),
            "clicking the center of the visible CTP2 tile diamond should hit that tile"
        );
        assert_eq!(
            camera.screen_to_tile(
                screen_x.saturating_add(TILE_WIDTH.checked_div(2_i32).unwrap_or(0_i32)),
                screen_y.saturating_add(TILE_HEIGHT.checked_div(2_i32).unwrap_or(0_i32)),
            ),
            Some(selected),
            "clicking the visible unit body above the diamond center should hit the unit tile"
        );
    }
}

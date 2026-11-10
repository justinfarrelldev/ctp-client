//! Rendering helpers for CTP2-style click-drag movement planning.

extern crate alloc;

use alloc::string::ToString;
use alloc::vec::Vec;

use sdl2::pixels::Color;
use sdl2::rect::{Point, Rect};
use sdl2::render::Canvas;
use crate::gameplay::runtime::fonts::Font;
use sdl2::video::Window;

use super::super::MovementInputState;
use super::super::view::Camera;
use super::text::draw_text;
use crate::gameplay::model::MapPoint;
use crate::gameplay::{GameplayError, runtime_error};

/// CTP2 `COLOR_GREEN` used for legal movement feedback.
const MOVEMENT_GO_COLOR: Color = Color::RGBA(0, 255, 0, 255);
/// CTP2 `COLOR_YELLOW` used for selected units that cannot currently move.
const MOVEMENT_WAIT_COLOR: Color = Color::RGBA(255, 255, 0, 255);
/// CTP2 `COLOR_RED` used for invalid movement feedback.
const MOVEMENT_STOP_COLOR: Color = Color::RGBA(230, 32, 32, 255);
/// CTP2 `COLOR_BLACK` used for turn-box frames/text.
const MOVEMENT_TEXT_COLOR: Color = Color::RGBA(0, 0, 0, 255);
/// Pixel offsets used to thicken movement-feedback lines.
const MOVEMENT_FEEDBACK_STROKE_OFFSETS: [i32; 1] = [0];
/// Length of each selected-unit bracket arm in screen pixels.
const SELECTION_BRACKET_LENGTH: i32 = 12;
/// Outset around a unit sprite target used for legacy geometry tests.
#[cfg(test)]
const SELECTION_BRACKET_MARGIN: i32 = 4;
/// Half extent of the original CTP2 map-icon selection bracket square.
#[cfg(test)]
const CTP2_SELECTION_HALF_EXTENT: i32 = 25;
/// Half-size of the original CTP2 turn box in pixels.
const TURN_BOX_EDGE_SIZE: i32 = 8;
/// Minimum half-size enforced by the original CTP2 renderer.
const TURN_BOX_MINIMUM_EDGE_SIZE: i32 = 4;

/// One screen-space point used by movement feedback geometry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct MovementScreenPoint {
    /// Screen x coordinate.
    pub(super) x: i32,
    /// Screen y coordinate.
    pub(super) y: i32,
}

/// One screen-space line segment used by movement feedback geometry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct MovementLineSegment {
    /// Segment start point.
    pub(super) start: MovementScreenPoint,
    /// Segment end point.
    pub(super) end: MovementScreenPoint,
}

/// One CTP2-style movement turn marker box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct MovementTurnMarker {
    /// Screen rectangle for the marker.
    pub(super) rect: Rect,
    /// One-based turn label painted inside the marker.
    pub(super) label: u32,
}

/// Returns the stroke offsets used by movement-feedback lines.
pub(super) const fn movement_feedback_stroke_offsets() -> &'static [i32] {
    &MOVEMENT_FEEDBACK_STROKE_OFFSETS
}

/// Returns CTP2-style movement path line segments for an origin and computed path.
pub(super) fn planned_path_segments(
    camera: &Camera,
    origin: MapPoint,
    path: &[MapPoint],
) -> Vec<MovementLineSegment> {
    let mut segments = Vec::with_capacity(path.len());
    let mut previous = origin;
    let mut anchor = tile_line_anchor(*camera, origin);
    for point in path {
        /* Released TileHighlight.cpp path segments follow wrapped neighbor
         * legs; adapt the server Cartesian public delta without claiming that
         * an unquoted yellow destination line is an authoritative route.
         */
        let delta = camera.leg_delta(previous, *point);
        let end = MovementScreenPoint { x: anchor.x.saturating_add(delta.0), y: anchor.y.saturating_add(delta.1) };
        segments.push(MovementLineSegment { start: anchor, end });
        previous = *point;
        anchor = end;
    }
    segments
}

/// Returns CTP2-style turn marker boxes for a computed path.
#[cfg(test)]
pub(super) fn planned_path_turn_markers(
    camera: &Camera,
    path: &[MapPoint],
    steps_per_turn: usize,
) -> Vec<MovementTurnMarker> {
    let normalized_steps = steps_per_turn.max(1_usize);
    let mut markers = Vec::new();
    for (index, point) in path.iter().enumerate() {
        let step_number = index.saturating_add(1_usize);
        if step_number.checked_rem(normalized_steps).unwrap_or(0_usize) != 0_usize {
            continue;
        }
        markers.push(MovementTurnMarker {
            rect: turn_marker_rect(camera, *point),
            label: u32::try_from(step_number.checked_div(normalized_steps).unwrap_or(1_usize))
                .map_or(u32::MAX, |value| value),
        });
    }
    markers
}

/* Released gfx/tilesys/TileHighlight.cpp::TiledMap::{DrawLegalMove,DrawUnfinishedMove} and
 * ui/aui_ctp2/SelItem.cpp path display consume an engine-computed path. This
 * client receives destination input authority, NOT a unit route quote:
 * docs/server-contract-repairs.md explicitly advertises unit_route_preview:false.
 * General tile cost cannot make a green path or turn count. Use yellow, labelled
 * destination feedback only; no inferred passability/route/ETA or scaling edits.
 */
/// Authoritative destinations remain unverified until a route-quote contract exists.
const fn route_style(state:&crate::gameplay::model::GameState)->(Color,bool) {
    if state.authoritative {(MOVEMENT_WAIT_COLOR,false)}else{(MOVEMENT_GO_COLOR,true)}
}
/// Validated known-only forecast leg/turn rendering and indexed bounds.
mod forecast;
/// One exact route/retained-journey descriptor for native painting and screen damage.
pub(in crate::gameplay::runtime) mod scene;
/// Draws the shared actual path descriptor in unchanged source order.
pub(super) fn draw_planned_path(canvas:&mut Canvas<Window>,input:&MovementInputState,state:&crate::gameplay::model::GameState,camera:&Camera,font:Option<&Font<'_, '_>>)->Result<(),GameplayError> {scene::Scene::capture(state,input).draw(canvas,camera,font)}
/// Independent original painter retained for order/geometry pixel regressions.
#[cfg(test)]
fn draw_planned_reference(
    canvas: &mut Canvas<Window>,
    input: &MovementInputState,
    state: &crate::gameplay::model::GameState,
    camera: &Camera,
    font: Option<&Font<'_, '_>>,
) -> Result<(), GameplayError> {
    if let Some(origin) = input.planned_path_origin() {
        let (mut color,quoted)=route_style(state);
        if input.planned_path().last().is_some_and(|point|current_offered_label(state,input,*point).is_some()) {color=MOVEMENT_GO_COLOR;}
        let empty: &[MapPoint]=&[];
        let path=if quoted {input.planned_path()}else{input.planned_path().last().map_or(empty,core::slice::from_ref)};
        for segment in planned_path_segments(camera,origin,path){draw_thick_line(canvas,segment,color)?;}
        if !quoted {if let Some(point)=input.planned_path().last().copied() {destination_label(canvas,font,Some(point),camera,destination_text(state,input,point))?;}}
        if let Some(id) = input.active_unit().filter(|_id|quoted) {
            for boundary in
                crate::gameplay::model::planning::turn_boundaries(state, id, input.planned_path())
            {
                let marker = MovementTurnMarker {
                    rect: turn_marker_rect(camera, boundary.point),
                    label: boundary.turn,
                };
                draw_turn_marker(
                    canvas,
                    font,
                    marker,
                    if boundary.turn == 1 {
                        MOVEMENT_GO_COLOR
                    } else {
                        MOVEMENT_WAIT_COLOR
                    },
                )?;
            }
        }
    }
    if input.planned_path().is_empty() {
        if let Some(unit) = state.selected_unit() {
            if let Some(viewer) = state.viewer.as_ref() {
                if let Some(order) = viewer.interface.movement_orders.iter().find(|order| crate::gameplay::model::UnitId::from_server_id(&order.unit_id) == unit.id || order.unit_ids.iter().any(|id| crate::gameplay::model::UnitId::from_server_id(id) == unit.id)) {
                    let destination=MapPoint::new(order.target_x,order.target_y);
                    for segment in planned_path_segments(camera, unit.position, &[destination]) { draw_thick_line(canvas, segment, MOVEMENT_WAIT_COLOR)?; }
                    destination_label(canvas,font,Some(destination),camera,destination_text(state,input,destination))?;
                }
            }
        }
    }
    if let Some(origin) = input.planned_bad_path_origin() {
        for segment in planned_path_segments(camera, origin, input.planned_bad_path()) {
            draw_thick_line(canvas, segment, MOVEMENT_STOP_COLOR)?;
        }
    }
    Ok(())
}

/// Explicit server-integration label: yellow vector is an intent, never a route.
fn destination_label(canvas:&mut Canvas<Window>,font:Option<&Font<'_, '_>>,point:Option<MapPoint>,camera:&Camera,label:&str)->Result<(),GameplayError> {
    if let Some((font,point))=font.zip(point) {
        let anchor=tile_line_anchor(*camera,point);
        super::text::map_zoom::at(canvas,Some(font),label,(anchor.x,anchor.y),MOVEMENT_WAIT_COLOR,camera.tile_width().div_euclid(94_u32).max(1_u32))?;
    }
    Ok(())
}

/* Shared original movement/attack/order chains and explicit budget diagnostic
 * are cited at ui_model/combat.rs::exhausted_at and transport/targeting.rs.
 * Exact offers may name their action. Per user follow-up, spent movement uses
 * the existing yellow line ONLY, no map text. Explicit failed attack status
 * still explains the observed budget; no new attack/traversal authority.
 */
/// Read current execution permission, never cache a quote inside a path gesture.
fn current_offered_label(state:&crate::gameplay::model::GameState,input:&MovementInputState,point:MapPoint)->Option<&'static str> {
    /* Released SelItem.cpp::SetDrawablePathDest/TileHighlight.cpp::DrawLegalMove
     * consume engine-tested legs (full source/LDL/current server admission chain
     * at runtime/movement/offers.rs). A single exact current moveActions quote
     * can color/name ONE adjacent leg; it supplies neither route nor turn ETA.
     * Revalidate on every descriptor capture so quote removal at a stationary
     * pointer removes green pixels/Move text as well as its valid cursor.
     */
    input.offered_label().or_else(||(input.planned_path().len()==1_usize&&input.active_unit().is_some_and(|unit|super::super::movement::offers::current_move(state,unit,point))).then_some("Move"))
}
/// Same admitted label drives native pixels and retained-scene dependencies.
fn destination_text(state:&crate::gameplay::model::GameState,input:&MovementInputState,point:MapPoint)->&'static str {
    if let Some(label)=current_offered_label(state,input,point) {return label;}
    if state.selected_unit.is_some_and(|unit|crate::gameplay::ui_model::combat::exhausted_at(state,unit,point)) {
        ""
    }else {"Destination only; route unavailable"}
}

/// Returns the bracket color used by the original unit actor selection overlay.
pub(super) const fn selection_feedback_color(can_move: bool) -> Color {
    if can_move {
        MOVEMENT_GO_COLOR
    } else {
        MOVEMENT_WAIT_COLOR
    }
}

/// Draws selected-unit brackets at the original CTP2 tile-centered bracket position.
pub(super) fn draw_screen_selection_brackets(
    canvas: &mut Canvas<Window>,
    camera: &Camera,
    position: (i32, i32),
    color: Color,
) -> Result<(), GameplayError> {
    let center_x = position
        .0
        .saturating_add(i32::try_from(camera.tile_width().div_euclid(2)).unwrap_or(0_i32));
    let center_y = position
        .1
        .saturating_add(i32::try_from(camera.tile_height().div_euclid(2)).unwrap_or(0_i32));
    let zoom=i32::try_from(camera.tile_width().div_euclid(94_u32)).unwrap_or(1_i32).max(1_i32);
    if zoom>1_i32 {
        canvas.set_draw_color(color);
        for segment in bracket_segments_for_bounds(-25_i32,-25_i32,25_i32,25_i32) {
            for offset in movement_feedback_stroke_offsets() {
                draw_scaled_selection_line(canvas,segment,(*offset,0_i32),(center_x,center_y),zoom)?;
                if *offset!=0_i32 {draw_scaled_selection_line(canvas,segment,(0_i32,*offset),(center_x,center_y),zoom)?;}
            }
        }
        return Ok(());
    }
    for segment in bracket_segments_for_bounds(
        center_x.saturating_sub(25),
        center_y.saturating_sub(25),
        center_x.saturating_add(25),
        center_y.saturating_add(25),
    ) {
        draw_thick_line(canvas, segment, color)?;
    }
    Ok(())
}

/// Enlarge each original fallback line pixel, preserving inclusive end caps.
fn draw_scaled_selection_line(canvas:&mut Canvas<Window>,segment:MovementLineSegment,offset:(i32,i32),center:(i32,i32),zoom:i32)->Result<(),GameplayError> {
    let x=segment.start.x.min(segment.end.x).saturating_add(offset.0).saturating_mul(zoom).saturating_add(center.0);
    let y=segment.start.y.min(segment.end.y).saturating_add(offset.1).saturating_mul(zoom).saturating_add(center.1);
    let width=segment.start.x.abs_diff(segment.end.x).saturating_add(1_u32).saturating_mul(u32::try_from(zoom).unwrap_or(1_u32));
    let height=segment.start.y.abs_diff(segment.end.y).saturating_add(1_u32).saturating_mul(u32::try_from(zoom).unwrap_or(1_u32));
    canvas.fill_rect(Rect::new(x,y,width,height)).map_err(runtime_error)
}

/// Returns selected-unit bracket line segments at the original CTP2 tile-centered position.
#[cfg(test)]
pub(super) fn tile_selection_bracket_segments(
    camera: &Camera,
    point: MapPoint,
) -> [MovementLineSegment; 8] {
    let center = tile_selection_anchor(*camera, point);
    bracket_segments_for_bounds(
        center.x.saturating_sub(CTP2_SELECTION_HALF_EXTENT),
        center.y.saturating_sub(CTP2_SELECTION_HALF_EXTENT),
        center.x.saturating_add(CTP2_SELECTION_HALF_EXTENT),
        center.y.saturating_add(CTP2_SELECTION_HALF_EXTENT),
    )
}

/// Returns selected-unit bracket line segments for a sprite target rectangle.
#[cfg(test)]
pub(super) fn selection_bracket_segments(target: Rect) -> [MovementLineSegment; 8] {
    let width = i32::try_from(target.width()).map_or(0_i32, |value| value);
    let height = i32::try_from(target.height()).map_or(0_i32, |value| value);
    bracket_segments_for_bounds(
        target.x().saturating_sub(SELECTION_BRACKET_MARGIN),
        target.y().saturating_sub(SELECTION_BRACKET_MARGIN),
        target
            .x()
            .saturating_add(width)
            .saturating_add(SELECTION_BRACKET_MARGIN),
        target
            .y()
            .saturating_add(height)
            .saturating_add(SELECTION_BRACKET_MARGIN),
    )
}

/// Returns CTP2 bracket corner segments for a rectangular bounds.
fn bracket_segments_for_bounds(
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
) -> [MovementLineSegment; 8] {
    let horizontal = SELECTION_BRACKET_LENGTH.min(right.saturating_sub(left));
    let vertical = SELECTION_BRACKET_LENGTH.min(bottom.saturating_sub(top));
    [
        MovementLineSegment::new(left, top, left.saturating_add(horizontal), top),
        MovementLineSegment::new(left, top, left, top.saturating_add(vertical)),
        MovementLineSegment::new(right, top, right.saturating_sub(horizontal), top),
        MovementLineSegment::new(right, top, right, top.saturating_add(vertical)),
        MovementLineSegment::new(right, bottom, right.saturating_sub(horizontal), bottom),
        MovementLineSegment::new(right, bottom, right, bottom.saturating_sub(vertical)),
        MovementLineSegment::new(left, bottom, left.saturating_add(horizontal), bottom),
        MovementLineSegment::new(left, bottom, left, bottom.saturating_sub(vertical)),
    ]
}

impl MovementLineSegment {
    /// Creates a movement line segment from integer coordinates.
    const fn new(start_x: i32, start_y: i32, end_x: i32, end_y: i32) -> Self {
        Self {
            start: MovementScreenPoint {
                x: start_x,
                y: start_y,
            },
            end: MovementScreenPoint { x: end_x, y: end_y },
        }
    }
}

/// Draws a thick screen-space line segment.
fn draw_thick_line(
    canvas: &mut Canvas<Window>,
    segment: MovementLineSegment,
    color: Color,
) -> Result<(), GameplayError> {
    canvas.set_draw_color(color);
    for offset in movement_feedback_stroke_offsets() {
        draw_line_with_offset(canvas, segment, *offset, 0_i32)?;
        if *offset != 0_i32 {
            draw_line_with_offset(canvas, segment, 0_i32, *offset)?;
        }
    }
    Ok(())
}

/// Draws a CTP2 movement turn marker box.
fn draw_turn_marker(
    canvas: &mut Canvas<Window>,
    font: Option<&Font<'_, '_>>,
    marker: MovementTurnMarker,
    color: Color,
) -> Result<(), GameplayError> {
    canvas.set_draw_color(color);
    canvas.fill_rect(marker.rect).map_err(runtime_error)?;
    canvas.set_draw_color(MOVEMENT_TEXT_COLOR);
    canvas.draw_rect(marker.rect).map_err(runtime_error)?;
    let label = marker.label.to_string();
    draw_text(
        canvas,
        font,
        &label,
        marker.rect.x().saturating_add(5_i32),
        marker.rect.y().saturating_add(4_i32),
        MOVEMENT_TEXT_COLOR,
    )
}

/// Draws one offset copy of a line segment.
fn draw_line_with_offset(
    canvas: &mut Canvas<Window>,
    segment: MovementLineSegment,
    x_offset: i32,
    y_offset: i32,
) -> Result<(), GameplayError> {
    canvas
        .draw_line(
            Point::new(
                segment.start.x.saturating_add(x_offset),
                segment.start.y.saturating_add(y_offset),
            ),
            Point::new(
                segment.end.x.saturating_add(x_offset),
                segment.end.y.saturating_add(y_offset),
            ),
        )
        .map_err(runtime_error)
}

/// Returns a CTP2 turn-marker rectangle centered on a tile path anchor.
fn turn_marker_rect(camera: &Camera, point: MapPoint) -> Rect {
    let anchor = tile_line_anchor(*camera, point);
    let zoom = i32::try_from(camera.tile_height().div_euclid(72_u32))
        .unwrap_or(1_i32)
        .max(1_i32);
    let edge = TURN_BOX_EDGE_SIZE
        .saturating_mul(zoom)
        .max(TURN_BOX_MINIMUM_EDGE_SIZE);
    let size = u32::try_from(edge.saturating_mul(2_i32)).map_or(8_u32, |value| value);
    Rect::new(
        anchor.x.saturating_sub(edge),
        anchor.y.saturating_sub(edge),
        size,
        size,
    )
}

/// Returns the original CTP2 path-line anchor for a tile.
fn tile_line_anchor(camera: Camera, point: MapPoint) -> MovementScreenPoint {
    let (x, y) = camera.tile_click_center_to_screen(point);
    MovementScreenPoint { x, y }
}

/// Returns the original CTP2 selected-unit bracket anchor for a tile.
#[cfg(test)]
fn tile_selection_anchor(camera: Camera, point: MapPoint) -> MovementScreenPoint {
    let (screen_x, screen_y) = camera.tile_to_screen(point);
    let half_width = i32::try_from(camera.tile_width())
        .map_or(0_i32, |value| value.checked_div(2_i32).unwrap_or(0_i32));
    let half_height = i32::try_from(camera.tile_height())
        .map_or(0_i32, |value| value.checked_div(2_i32).unwrap_or(0_i32));
    MovementScreenPoint {
        x: screen_x.saturating_add(half_width),
        y: screen_y.saturating_add(half_height),
    }
}

#[cfg(test)]
mod repaired_tests {
    /// Spent retained journeys use yellow geometry only, not map exhaustion text.
    #[test]
    fn retained_warrior_without_movement_has_no_map_text_but_retains_attack_diagnostic() {
        let viewer:crate::gameplay::server::ServerProjection=serde_json::from_value(serde_json::json!({"revision":634_i64,"turn":35_u32,"viewer_player_id":"me","tiles":[{"id":"origin","x":21_u16,"y":63_u16,"terrain":"TERRAIN_PLAINS"},{"id":"settler-tile","x":21_u16,"y":64_u16,"terrain":"TERRAIN_PLAINS"}],"units":[{"id":"warrior","owner_id":"me","tile_id":"origin","type_id":"UNIT_WARRIOR","army_id":"troops","movement":0_i16,"first_move":false},{"id":"settler","owner_id":"other","tile_id":"settler-tile","type_id":"UNIT_SETTLER"}],"movement_orders":[{"unit_id":"warrior","unit_ids":["warrior"],"target_x":21_u16,"target_y":64_u16}]})).expect("fileless retained journey shape, not a live historical receipt");
        let state=crate::gameplay::model::GameState::from_server_projection(&viewer,2_u8,1_u64);
        let input=crate::gameplay::runtime::MovementInputState::default();
        assert_eq!(super::destination_text(&state,&input,crate::gameplay::model::MapPoint::new(21_u16,64_u16)),"","yellow line only, no movement-exhaustion map text");
        assert!(crate::gameplay::ui_model::combat::unavailable_reason(&state,crate::gameplay::model::UnitId::from_server_id("warrior"),crate::gameplay::model::MapPoint::new(21_u16,64_u16)).contains("movement remaining"),"explicit attack failure retains precise budget explanation");
    }
    use super::{route_style,MOVEMENT_WAIT_COLOR};
    use crate::gameplay::{model::GameState,server::ServerProjection};
    use serde_json::json;
    /// Independent old draw branches certify exact operation order and shared footprint coverage.
    #[test]
    fn shared_route_descriptor_preserves_original_lines_markers_and_retained_journey_order() {
        let result=crate::gameplay::runtime::test_support::with_canvas((800_u32,600_u32),|canvas| {
            let _scope=crate::gameplay::display::Scope::new((800_u32,600_u32));
            let source:ServerProjection=serde_json::from_value(json!({"revision":7_i64,"viewer_player_id":"human","turn":1_u32,"world":{"width":8_u16,"height":8_u16,"coordinate_system":"cartesian"},"tiles":[{"id":"a","x":3_u16,"y":3_u16,"terrain":"TERRAIN_PLAINS"},{"id":"b","x":4_u16,"y":3_u16,"terrain":"TERRAIN_PLAINS"}],"units":[{"id":"u","owner_id":"human","type_id":"UNIT_WARRIOR","tile_id":"a","movement":100_u16}]})).map_err(|error|error.to_string())?;
            for authoritative in [true,false] {
                let mut state=GameState::from_server_projection(&source,1_u8,42_u64);state.authoritative=authoritative;let camera=crate::gameplay::runtime::Camera::centered_on_selected(&state);let mut input=crate::gameplay::runtime::MovementInputState::default();
                for case in 0_u8..4_u8 {
                    match case {
                        0_u8=>{},1_u8=>{assert!(crate::gameplay::runtime::movement::begin_or_activate_unit_drag(&mut state,&mut input,crate::gameplay::model::MapPoint::new(3_u16,3_u16)),"synthetic own unit activates through actual map semantic");},
                        2_u8=>input.preview_path_to(&state,crate::gameplay::model::MapPoint::new(4_u16,3_u16)),
                        _=>{input.cancel_drag();state.viewer.as_mut().ok_or("viewer")?.interface.movement_orders.push(serde_json::from_value(json!({"unit_id":"u","target_x":5_u16,"target_y":3_u16})).map_err(|error|error.to_string())?);}
                    }
                    canvas.set_draw_color(sdl2::pixels::Color::BLACK);canvas.clear();super::draw_planned_reference(canvas,&input,&state,&camera,None).map_err(|error|error.to_string())?;let expected=canvas.read_pixels(None,sdl2::pixels::PixelFormatEnum::RGBA32)?;let color=canvas.draw_color();
                    canvas.set_draw_color(sdl2::pixels::Color::BLACK);canvas.clear();super::draw_planned_path(canvas,&input,&state,&camera,None).map_err(|error|error.to_string())?;assert_eq!(expected,canvas.read_pixels(None,sdl2::pixels::PixelFormatEnum::RGBA32)?,"source path order/geometry case{case} authoritative{authoritative}");assert_eq!(color,canvas.draw_color(),"source terminal line/turn primitive state");
                }
            }Ok(())
        });assert!(result.is_ok(),"shared exact source path descriptor: {result:?}");
    }
    #[test]
    fn repaired_route_intents_never_show_green_legal_paths_or_fabricated_turn_quotes() {
        let viewer:ServerProjection=serde_json::from_value(json!({"revision":7_i64,"turn":1_u32,"contract":{"version":2_u32,"features":{"unit_route_preview":false,"retained_movement_orders":true}},"tiles":[{"id":"a","x":0_u16,"y":0_u16,"terrain":"plains","planning":{"cost":1_i64}}]})).expect("current no-route-preview contract");
        let state=GameState::from_server_projection(&viewer,1_u8,1_u64);
        assert_eq!(route_style(&state),(MOVEMENT_WAIT_COLOR,false),"general cost/destination authorization is not a route or ETA");
    }
}

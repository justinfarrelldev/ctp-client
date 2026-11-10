//! The SAME source route/intent descriptor drives painting and exact damage.
use super::{MovementInputState,Camera,Font,MOVEMENT_GO_COLOR,MOVEMENT_WAIT_COLOR,MOVEMENT_STOP_COLOR,MovementTurnMarker,planned_path_segments,draw_thick_line,draw_turn_marker,turn_marker_rect,destination_label};
use crate::gameplay::{GameplayError,model::{GameState,MapPoint,UnitId,planning::TurnBoundary}};
use sdl2::{pixels::Color,rect::Rect,render::Canvas,video::Window};
/// Existing painter order, including empty local path followed by a received journey.
#[derive(PartialEq,Eq)]
enum Part {
    /// One current source path/color in canonical coordinates.
    Line {/// Current displayed origin, never a dispatch rebase.
        origin:MapPoint,/// Exact currently rendered canonical legs.
        path:Vec<MapPoint>,/// Current approved source feedback color.
        color:Color},
    /// The existing explicit no-route-quote label.
    Destination(MapPoint,&'static str),
    /// Explicit local-preview boundary only, never a multiplayer route quote.
    Turn(TurnBoundary),
    /// Actual read-only known route, with supplied owner-turn offsets.
    Forecast(alloc::sync::Arc<crate::gameplay::server::route_preview::Forecast>),
}
/// Source lines and labels, not commands, traversal rules or a fabricated route quote.
#[derive(PartialEq,Eq)]
pub(in crate::gameplay::runtime) struct Scene {
    /// Exact existing draw order; no state, command, revision or native pointers retained.
    parts:Vec<Part>,
}
impl Scene {
    /* Released ctp2_source/ctp2_code/gfx/tilesys/TileHighlight.cpp::
     * DrawLegalMove/DrawUnfinishedMove and ui/aui_ctp2/SelItem.cpp::
     * SetSelectUnit/Refresh own source path lifecycle. Current server retained
     * movement_orders supplies destinations, NOT a legal route/ETA: preserve
     * the existing yellow vector and exact client destination label. Capture
     * that actual selected-unit first matching order as well as local drags.
     * This fixes missed root invalidation on received journeys; opaque command,
     * player/army/tile metadata never becomes a paint dependency or authority.
     */
    /// Capture exactly existing `draw_planned_path` branches, without native work.
    pub(in crate::gameplay::runtime) fn capture(state:&GameState,input:&MovementInputState)->Self {
        let mut parts=Vec::new();
        if crate::gameplay::runtime::route_preview::target::supported(state) {
            if let Some((unit,target))=crate::gameplay::runtime::route_preview::target::current(state,input).filter(|&(_,target)|crate::gameplay::runtime::route_preview::target::ordinary(state,input,target)) {
                if let Some(forecast)=input.route.forecast(state,unit,target) {parts.push(Part::Forecast(forecast));}else{parts.push(Part::Destination(target,if input.route.pending() {"Route preview pending"}else{"Route preview unavailable"}));}
                return Self {parts};
            }
        }
        if let Some(origin)=input.planned_path_origin() {
            let (mut color,quoted)=super::route_style(state);
            if input.planned_path().last().is_some_and(|point|super::current_offered_label(state,input,*point).is_some()) {color=MOVEMENT_GO_COLOR;}
            let path=if quoted {input.planned_path().to_vec()}else{input.planned_path().last().copied().into_iter().collect()};
            parts.push(Part::Line {origin,path,color});if !quoted {parts.extend(input.planned_path().last().copied().map(|point|Part::Destination(point,super::destination_text(state,input,point))));}
            if let Some(id)=input.active_unit().filter(|_id|quoted) {parts.extend(crate::gameplay::model::planning::turn_boundaries(state,id,input.planned_path()).into_iter().map(Part::Turn));}
        }
        if input.planned_path().is_empty() {
            if let Some((unit,viewer))=state.selected_unit().zip(state.viewer.as_ref()) {
                if let Some(order)=viewer.interface.movement_orders.iter().find(|order|UnitId::from_server_id(&order.unit_id)==unit.id||order.unit_ids.iter().any(|id|UnitId::from_server_id(id)==unit.id)) {let destination=MapPoint::new(order.target_x,order.target_y);parts.push(Part::Line {origin:unit.position,path:vec![destination],color:MOVEMENT_WAIT_COLOR});parts.push(Part::Destination(destination,super::destination_text(state,input,destination)));}
            }
        }
        if let Some(origin)=input.planned_bad_path_origin(){parts.push(Part::Line {origin,path:input.planned_bad_path().to_vec(),color:MOVEMENT_STOP_COLOR});}
        Self {parts}
    }
    /// Original layer order, shared with bounding, never canonical route execution.
    #[expect(clippy::pattern_type_mismatch,reason="Borrow non-Copy ordered source descriptors without cloning their paths per copy")]
    pub(super) fn draw(&self,canvas:&mut Canvas<Window>,camera:&Camera,font:Option<&Font<'_, '_>>)->Result<(),GameplayError> {
        for part in &self.parts {
            match part {
                Part::Forecast(forecast)=>super::forecast::draw(canvas,camera,font,forecast)?,
                Part::Line {origin,path,color}=>for segment in planned_path_segments(camera,*origin,path){draw_thick_line(canvas,segment,*color)?;},
                Part::Destination(point,label)=>destination_label(canvas,font,Some(*point),camera,label)?,
                Part::Turn(boundary)=>draw_turn_marker(canvas,font,MovementTurnMarker {rect:turn_marker_rect(camera,boundary.point),label:boundary.turn},if boundary.turn==1_u32 {MOVEMENT_GO_COLOR}else{MOVEMENT_WAIT_COLOR})?,
            }
        }Ok(())
    }
    /// Same signed wrapped segments, exact native label metrics and original turn boxes.
    #[expect(clippy::pattern_type_mismatch,reason="Borrow non-Copy ordered source descriptors without cloning their paths to bound them")]
    pub(in crate::gameplay::runtime) fn bounds(&self,camera:&Camera,font:Option<&Font<'_, '_>>)->Vec<Rect> {
        let mut regions=Vec::new();
        for instance in camera.copies() {for part in &self.parts {
            match part {
                Part::Forecast(forecast)=>regions.extend(super::forecast::bounds(&instance,font,forecast)),
                Part::Line {origin,path,..}=>for segment in planned_path_segments(&instance,*origin,path) {let left=segment.start.x.min(segment.end.x);let top=segment.start.y.min(segment.end.y);regions.push(Rect::new(left,top,segment.start.x.abs_diff(segment.end.x).saturating_add(1_u32),segment.start.y.abs_diff(segment.end.y).saturating_add(1_u32)));},
                Part::Destination(point,label)=>if !label.is_empty() {if let Some(font)=font {if let Ok((width,height))=font.size_of(label) {let anchor=super::tile_line_anchor(instance,*point);let zoom=instance.tile_width().div_euclid(94_u32).max(1_u32);regions.push(Rect::new(anchor.x,anchor.y,width.saturating_mul(zoom),height.saturating_mul(zoom)));}}},
                Part::Turn(boundary)=>{let rect=turn_marker_rect(&instance,boundary.point);let label=boundary.turn.to_string();let size=font.and_then(|font|font.size_of(&label).ok()).unwrap_or_else(||(u32::try_from(label.len()).unwrap_or(u32::MAX).saturating_mul(6_u32),8_u32));regions.push(rect.union(Rect::new(rect.x().saturating_add(5_i32),rect.y().saturating_add(4_i32),size.0,size.1)));},
            }
        }}regions
    }
}

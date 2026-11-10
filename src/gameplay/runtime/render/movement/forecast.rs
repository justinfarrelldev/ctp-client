//! Literal validated forecast legs/owner-turn markers, never destination geometry as a path.
use super::{Camera,Font,MOVEMENT_GO_COLOR,MOVEMENT_WAIT_COLOR,MovementTurnMarker,planned_path_segments,draw_thick_line,draw_turn_marker,turn_marker_rect,destination_label};
use crate::gameplay::{GameplayError,model::MapPoint,server::route_preview::{Forecast,Status,Step}};
use sdl2::{rect::Rect,render::Canvas,video::Window};

/// Current known moves are green; every supplied future owner budget is yellow.
const fn color(offset:u32)->sdl2::pixels::Color {if offset==0_u32 {MOVEMENT_GO_COLOR}else{MOVEMENT_WAIT_COLOR}}
/// Only supplied offset transitions and a complete arrival establish a valid turn marker.
fn marker(forecast:&Forecast,index:usize,step:Step)->Option<u32> {
    let next=index.checked_add(1_usize).and_then(|index|forecast.steps().get(index));
    (next.is_some_and(|next|next.owner_turn_offset>step.owner_turn_offset)||(next.is_none()&&forecast.status()==Status::Complete)).then(||step.owner_turn_offset.saturating_add(1_u32))
}
/// Explicit server outcome label; partial is placed at known frontier, never connected to unknown target.
fn label(forecast:&Forecast)->Option<(MapPoint,&'static str)> {
    match forecast.status() {Status::Complete=>None,Status::Partial=>forecast.steps().last().map(|step|(step.point,"Route incomplete")),Status::Blocked=>Some((forecast.scope().target(),"No route")),Status::Unknown=>Some((forecast.scope().target(),"Route unknown")),Status::Unavailable=>Some((forecast.scope().target(),"Route preview unavailable"))}
}
/// Paint only indexed visible known legs with exactly the supplied forecast turn offsets.
pub(super) fn draw(canvas:&mut Canvas<Window>,camera:&Camera,font:Option<&Font<'_, '_>>,forecast:&Forecast)->Result<(),GameplayError> {
    /* Released ctp2_source/ctp2_code/ui/aui_ctp2/SelItem.cpp::SelectedItem::
     * SetDrawablePathDest -> UnitAstar::FindPath and gfx/tilesys/TileHighlight.cpp::
     * TiledMap::{DrawLegalMove,DrawUnfinishedMove} walk individual engine legs,
     * coloring movement budgets and drawing turn boxes. Current server
     * visibility/route_preview.go supplies known-only legs/owner_turn_offset;
     *0=current,1=next owner begin. Label offset+1, not local tile cost/AP math.
     * Complete arrival/actual offset transitions alone establish markers;
     * partial stops at known frontier, with NO fabricated segment into unknown
     * terrain and no fictitious arrival turn. Read-only forecasts are not
     * commands or promises; dispatch/execution retain independent authority.
     * Existing source path colors, turn-box geometry/map zoom/fonts stay intact;
     * there is no new LDL control or global UI scaling. A worker-built immutable
     * canonical chunk index bounds native work instead of scanning1M legs per
     * camera copy. Exact adjacent canonical deltas handle real wrap seams.
     */
    for index in forecast.visible_indices(camera.visible_grid_bounds()) {
        let Some(&step)=forecast.steps().get(index) else {continue;};let from=index.checked_sub(1_usize).and_then(|index|forecast.steps().get(index)).map_or(forecast.scope().origin(),|previous|previous.point);
        for segment in planned_path_segments(camera,from,&[step.point]) {draw_thick_line(canvas,segment,color(step.owner_turn_offset))?;}
        if let Some(label)=marker(forecast,index,step) {draw_turn_marker(canvas,font,MovementTurnMarker {rect:turn_marker_rect(camera,step.point),label},color(step.owner_turn_offset))?;}
    }
    if let Some((point,text))=label(forecast) {destination_label(canvas,font,Some(point),camera,text)?;}Ok(())
}
/// Exact same visible legs/markers/text bound damage, with no full-route clone or scan.
pub(super) fn bounds(camera:&Camera,font:Option<&Font<'_, '_>>,forecast:&Forecast)->Vec<Rect> {
    let mut regions=Vec::new();
    for index in forecast.visible_indices(camera.visible_grid_bounds()) {
        let Some(&step)=forecast.steps().get(index) else {continue;};let from=index.checked_sub(1_usize).and_then(|index|forecast.steps().get(index)).map_or(forecast.scope().origin(),|previous|previous.point);
        for segment in planned_path_segments(camera,from,&[step.point]) {regions.push(Rect::new(segment.start.x.min(segment.end.x),segment.start.y.min(segment.end.y),segment.start.x.abs_diff(segment.end.x).saturating_add(1_u32),segment.start.y.abs_diff(segment.end.y).saturating_add(1_u32)));}
        if let Some(turn)=marker(forecast,index,step) {let text=turn.to_string();let size=font.and_then(|font|font.size_of(&text).ok()).unwrap_or_else(||(u32::try_from(text.len()).unwrap_or(u32::MAX).saturating_mul(6_u32),8_u32));let rect=turn_marker_rect(camera,step.point);regions.push(rect.union(Rect::new(rect.x().saturating_add(5_i32),rect.y().saturating_add(4_i32),size.0,size.1)));}
    }
    if let Some((point,text))=label(forecast) {if let Some(font)=font {if let Ok((width,height))=font.size_of(text) {let anchor=super::tile_line_anchor(*camera,point);let zoom=camera.tile_width().div_euclid(94_u32).max(1_u32);regions.push(Rect::new(anchor.x,anchor.y,width.saturating_mul(zoom),height.saturating_mul(zoom)));}}}regions
}

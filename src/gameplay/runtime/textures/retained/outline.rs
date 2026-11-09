//! Exact source white-edge runs, vertically merged without closing wrap seams.
use super::super::GameplayTextures;
use crate::gameplay::{GameplayError,runtime_error,runtime::radar::viewport::ViewRect};
use sdl2::{pixels::Color,rect::Rect,render::{Canvas,BlendMode},video::Window};
use alloc::collections::BTreeMap;
/// One current outline in original logical chart coordinates; no textures/uploads.
#[derive(Default)]
pub(super) struct Cache {
    /// Exact original rectangular view coverage and chart bounds.
    key:Option<(Vec<ViewRect>,Rect)>,
    /// Nonoverlapping rectangles covering exact source real-edge white pixels.
    runs:Vec<Rect>,
}
/// Returns false for transforms/blends requiring the unchanged original line painter.
pub(in crate::gameplay::runtime) fn draw(canvas:&mut Canvas<Window>,textures:&GameplayTextures<'_>,rect:Rect,views:Vec<ViewRect>)->Result<bool,GameplayError> {
    let exact=|value:f32|[1_u16,2_u16,4_u16,8_u16].into_iter().any(|factor|f32::from(factor).to_bits()==value.to_bits());let scale=canvas.scale();
    if !exact(scale.0)||!exact(scale.1)||!matches!(canvas.blend_mode(),BlendMode::None|BlendMode::Blend) {return Ok(false);}
    let mut cache=textures.retained.outline.try_borrow_mut().map_err(|error|runtime_error(error.to_string()))?;
    let key=(views,rect);
    if cache.key.as_ref()!=Some(&key) {cache.runs=runs(&key.0,rect);cache.key=Some(key);}
    canvas.set_draw_color(Color::RGB(255_u8,255_u8,255_u8));canvas.fill_rects(&cache.runs).map_err(runtime_error)?;Ok(true)
}
/// Exact source real-edge pixels, merging identical consecutive horizontal runs.
pub(super) fn runs(views:&[ViewRect],rect:Rect)->Vec<Rect> {
    /* Released radarmap.cpp::RadarMap::RenderViewRect and installed
     * controlpanel.ldl::RadarWindow.RadarMap draw real white rectangle edges,
     * NOT closing lines on wrapped seams. Share ViewRect::lines with direct
     * painting, then merge only identical white row runs. Keep the original
     * bounded renderer-local cache; no texture uploads or per-pixel probes.
     */
    let bounds:Vec<_>=views.iter().flat_map(|view|view.lines()).filter_map(|line|line.intersection(rect)).collect();
    let mut active:BTreeMap<(i32,u32),Rect>=BTreeMap::new();let mut finished=Vec::new();
    for y in rect.y()..rect.bottom() {
        let mut next=BTreeMap::new();
        for (left,right) in intervals(&bounds,y) {let width=u32::try_from(right.saturating_sub(left)).unwrap_or(0_u32);let key=(left,width);let merged=active.remove(&key).map_or_else(||Rect::new(left,y,width,1_u32),|prior|Rect::new(left,prior.y(),width,prior.height().saturating_add(1_u32)));next.insert(key,merged);}
        finished.extend(active.into_values());active=next;
    }
    finished.extend(active.into_values());finished
}
/// Sorted half-open row intervals of the exact clipped rectangle union.
fn intervals(bounds:&[Rect],y:i32)->Vec<(i32,i32)> {merge(bounds.iter().filter(|rect|y>=rect.y()&&y<rect.bottom()).map(|rect|(rect.x(),rect.right())).collect())}
/// Touching runs merge too: adjacent covered pixels have no internal boundary.
fn merge(mut spans:Vec<(i32,i32)>)->Vec<(i32,i32)> {
    spans.sort_unstable();let mut merged:Vec<(i32,i32)>=Vec::new();
    for (left,right) in spans {if left>=right {continue;}
        if let Some(last)=merged.last_mut().filter(|last|left<=last.1) {last.1=last.1.max(right);}else{merged.push((left,right));}}
    merged
}

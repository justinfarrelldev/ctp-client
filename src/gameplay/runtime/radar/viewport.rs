//! One released-style map-view rectangle, with only supported seam fragments.
use super::{Camera,Projection};
use crate::gameplay::ui_model::MENU_BAR_HEIGHT;
use sdl2::rect::Rect;

/* Released ctp2_source/ctp2_code/ui/aui_ctp2/radarmap.cpp::RenderViewRect reads
 * ONE TiledMap::GetMapViewRect, clips bounded axes and splits supported wraps.
 * Its eight white lines do NOT close rectangles on artificial wrapping seams.
 * controlpanel.ldl::RadarWindow.RadarMap is the complete rectangular chart.
 * Server cells/main camera are Cartesian: invert current screen corners into
 * the source staggered row chart and conservatively enclose them. This is a
 * navigation envelope, not authoritative visible cells or a route quote.
 * Never enumerate Camera::copies: periodic map AABBs previously painted another
 * floating box in the old diamond's void corners (November9 screenshot).
 * Full formulas/canonical adaptation: CTP2-minimap-fully-explained.md.
 */
/// One clipped map-view fragment; false edges are wrapping seams, not white lines.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub(in crate::gameplay::runtime) struct ViewRect {
    /// Complete chart bounds, retaining caller clipping.
    plot:Rect,
    /// Already split/clipped half-open navigation bounds.
    envelope:Rect,
    /// Real source left/right/top/bottom boundaries.
    edges:[bool;4_usize],
}
impl ViewRect {
    /// Exact clipped footprint used by native/cache regression checks.
    pub(in crate::gameplay::runtime) fn clipped_bounds(self)->Option<Rect> {self.plot.intersection(self.envelope)}
    /// Tests navigation bounds only; no gameplay visibility inference.
    #[cfg(test)]
    pub(in crate::gameplay::runtime) fn contains_point(self,point:(i32,i32))->bool {self.plot.contains_point(point)&&self.envelope.contains_point(point)}
    /// Exact source white lines; omit the artificial closing edge at a wrap seam.
    pub(in crate::gameplay::runtime) fn lines(self)->Vec<Rect> {
        let Some(rect)=self.clipped_bounds() else {return Vec::new();};
        let mut lines=Vec::with_capacity(4_usize);
        for (enabled,line) in [
            (self.edges[0_usize],Rect::new(rect.x(),rect.y(),1_u32,rect.height())),
            (self.edges[1_usize],Rect::new(rect.right().saturating_sub(1_i32),rect.y(),1_u32,rect.height())),
            (self.edges[2_usize],Rect::new(rect.x(),rect.y(),rect.width(),1_u32)),
            (self.edges[3_usize],Rect::new(rect.x(),rect.bottom().saturating_sub(1_i32),rect.width(),1_u32)),
        ] {if enabled {if let Some(clipped)=line.intersection(self.plot) {lines.push(clipped);}}}
        lines
    }
}
/// Conservative source-chart envelope of the current primary main-map camera.
fn view_rect(projection:Projection,camera:&Camera)->Option<Rect> {
    let origin=camera.tile_click_center_to_screen(projection.minimum);
    let sx=i64::from(camera.tile_width().div_euclid(2_u32));
    let sy=i64::from(camera.tile_height().div_euclid(3_u32));
    let product=sx.checked_mul(sy)?;
    let project=|x:i32,y:i32|->Option<(i32,i32)> {
        let dx=i64::from(x).checked_sub(i64::from(origin.0))?;
        let dy=i64::from(y).checked_sub(i64::from(origin.1))?;
        let horizontal=dy.checked_mul(sx)?.checked_mul(3_i64)?.checked_add(dx.checked_mul(sy)?)?.checked_add(product.checked_mul(2_i64)?)?;
        let vertical=dy.checked_mul(sx)?.checked_sub(dx.checked_mul(sy)?)?.checked_add(product)?;
        Some((
            projection.plot.x().checked_add(i32::try_from(horizontal.checked_mul(i64::from(projection.plot.width()))?.div_euclid(product.checked_mul(4_i64)?.checked_mul(i64::from(projection.width))?)).ok()?)?,
            projection.plot.y().checked_add(i32::try_from(vertical.checked_mul(i64::from(projection.plot.height()))?.div_euclid(product.checked_mul(2_i64)?.checked_mul(i64::from(projection.height))?)).ok()?)?,
        ))
    };
    let menu=i32::try_from(MENU_BAR_HEIGHT).ok()?;let screen=crate::gameplay::display::map_signed();
    let corners=[project(0_i32,menu)?,project(screen.0,menu)?,project(screen.0,screen.1)?,project(0_i32,screen.1)?];
    let (mut left,right,top,bottom)=corners.into_iter().fold((i32::MAX,i32::MIN,i32::MAX,i32::MIN),|(left,right,top,bottom),(x,y)|(left.min(x),right.max(x),top.min(y),bottom.max(y)));
    let width=right.checked_sub(left)?.checked_add(1_i32)?;
    // Row-layout modulo applies even to bounded physical worlds. Place the ONE
    // view near its chart center before topology-specific clipping/splitting.
    let center=i64::from(left).checked_add(i64::from(width).div_euclid(2_i64))?;
    let periods=center.checked_sub(i64::from(projection.plot.x()))?.div_euclid(i64::from(projection.plot.width()));
    left=i32::try_from(i64::from(left).checked_sub(periods.checked_mul(i64::from(projection.plot.width()))?)?).ok()?;
    Some(Rect::new(left,top,u32::try_from(width).ok()?,u32::try_from(bottom.checked_sub(top)?.checked_add(1_i32)?).ok()?))
}
/// One bounded or wrapped interval and its true endpoint flags.
struct Interval {
    /// Half-open chart coordinates.
    start:i32,
    /// Exclusive end.
    end:i32,
    /// Actual low boundary, not an artificial seam.
    low:bool,
    /// Actual high boundary, not an artificial seam.
    high:bool,
}
/// Clip bounded axes; at most two wrapping pieces, never duplicated full worlds.
fn intervals(start:i32,size:u32,origin:i32,length:u32,wrap:bool)->Vec<Interval> {
    let length=i32::try_from(length).unwrap_or(i32::MAX);let size=i32::try_from(size).unwrap_or(i32::MAX);let maximum=origin.saturating_add(length);
    if length<=0_i32||size<=0_i32 {return Vec::new();}
    if !wrap {
        let left=start.max(origin);let right=start.saturating_add(size).min(maximum);
        return if left<right {vec![Interval {start:left,end:right,low:true,high:true}]}else{Vec::new()};
    }
    if size>=length {return vec![Interval {start:origin,end:maximum,low:true,high:true}];}
    let left=origin.saturating_add(start.saturating_sub(origin).rem_euclid(length));let right=left.saturating_add(size);
    if right<=maximum {vec![Interval {start:left,end:right,low:true,high:true}]}
    else {vec![Interval {start:left,end:maximum,low:true,high:false},Interval {start:origin,end:origin.saturating_add(right.saturating_sub(maximum)),low:false,high:true}]}
}
/// Source primary bounds plus only the physical world's supported wrap fragments.
pub(super) fn instances(projection:Projection,camera:&Camera)->Vec<ViewRect> {
    let Some(bounds)=view_rect(projection,camera) else {return Vec::new();};
    let columns=intervals(bounds.x(),bounds.width(),projection.plot.x(),projection.plot.width(),projection.wrap.0);
    let rows=intervals(bounds.y(),bounds.height(),projection.plot.y(),projection.plot.height(),projection.wrap.1);
    let mut result=Vec::new();
    for row in &rows {for column in &columns {
        let envelope=Rect::new(column.start,row.start,u32::try_from(column.end.saturating_sub(column.start)).unwrap_or(1_u32),u32::try_from(row.end.saturating_sub(row.start)).unwrap_or(1_u32));
        result.push(ViewRect {plot:projection.plot,envelope,edges:[column.low,column.high,row.low,row.high]});
    }}result
}
/// Unsplit primary source-chart bounds for independent pan/zoom controls.
#[cfg(test)]
pub(super) fn bounds(projection:Projection,camera:&Camera)->Option<Rect> {view_rect(projection,camera)}

//! Bounded integer equivalent of the released radar Scale16 sampling kernel.
use super::Projection;
use crate::gameplay::{assets::pixel::{expand5,expand6},assets::tile::PixelFormat,model::MapPoint};

/// One observed cell's actual color and original-packing provenance.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub(in crate::gameplay::runtime) struct Cell {
    /// Exact displayed RGB; hidden/missing cells are black.
    pub(in crate::gameplay::runtime) rgb:[u8;3],
    /// True only for original packed colors (or literal black), not fallback art.
    pub(in crate::gameplay::runtime) native:bool,
}
/// At most four source-cell dependencies with exact rational weights.
#[derive(Clone,Copy)]
pub(in crate::gameplay::runtime) struct Kernel {
    /// Zero-weight entries are never observed or retained as dependencies.
    taps:[(MapPoint,u64);4],
    /// Common positive denominator; bounded by the fixed174px source widget.
    denominator:u64,
}
impl Kernel {
    /// Source pixel scan and optional half-source-pixel filtered phase.
    pub(in crate::gameplay::runtime) fn new(projection:Projection,x:i32,y:i32,filter:bool)->Option<Self> {
        /* Released ctp2_source/ctp2_code/ui/aui_ctp2/radarmap.cpp::RadarMap::RenderMap creates a
         *2W x H temporary chart, then ui/aui_utils/primitives.cpp::
         * primitives_Scale16 uses source=destination*ratio, minus0.5 only
         * when Filter is on. Its bilinear channels truncate in565/555 space.
         * Use exact integer fractions instead of repeated floating additions.
         * ORIGINAL BUG FIX: Scale16 reads negative row/column at its first
         * filtered pixel and reads past the last source row/column. Clamp
         * BOTH taps to the actual chart edge, never read arbitrary memory or
         * invent contacts from outside public geometry. This per-source filter
         * is not a UI-scaling/resampling change; SDL density stays nearest.
         */
        if !projection.plot.contains_point((x,y)) {return None;}
        if !filter {let point=projection.tile_at(x,y)?;return Some(Self {taps:[(point,1_u64),(point,0_u64),(point,0_u64),(point,0_u64)],denominator:1_u64});}
        let dx=i64::from(x.checked_sub(projection.plot.x())?);let dy=i64::from(y.checked_sub(projection.plot.y())?);
        let pw=i64::from(projection.plot.width());let ph=i64::from(projection.plot.height());
        let columns=axis(dx.checked_mul(i64::from(projection.width))?.checked_mul(4_i64)?.checked_sub(pw)?,pw.checked_mul(2_i64)?,i64::from(projection.width).checked_mul(2_i64)?)?;
        let rows=axis(dy.checked_mul(i64::from(projection.height))?.checked_mul(2_i64)?.checked_sub(ph)?,ph.checked_mul(2_i64)?,i64::from(projection.height))?;
        let mut taps=[(source(projection,columns[0_usize].0,rows[0_usize].0)?,0_u64);4_usize];
        for (index,(column,row)) in [(0_usize,0_usize),(1_usize,0_usize),(0_usize,1_usize),(1_usize,1_usize)].into_iter().enumerate() {taps[index]=(source(projection,columns[column].0,rows[row].0)?,columns[column].1.checked_mul(rows[row].1)?);}
        Some(Self {taps,denominator:u64::try_from(pw.checked_mul(ph)?.checked_mul(4_i64)?).ok()?})
    }
    /// Distinct callers memoize only positive-weight actual cell reads.
    pub(in crate::gameplay::runtime) const fn taps(self)->[(MapPoint,u64);4] {self.taps}
    /// Mix packed original channels; explicit asset fallbacks retain8-bit precision.
    pub(in crate::gameplay::runtime) fn mix(self,format:PixelFormat,mut color:impl FnMut(MapPoint)->Cell)->[u8;3] {
        let cells=self.taps.map(|(point,weight)|if weight==0_u64 {Cell{rgb:[0_u8;3_usize],native:true}}else{color(point)});
        let native=cells.iter().all(|cell|cell.native);let green_shift=if format==PixelFormat::Rgb565 {2_u8}else{3_u8};let mut output=[0_u8;3_usize];
        for (channel,value) in output.iter_mut().enumerate() {
            let shift=if native {if channel==1_usize {green_shift}else{3_u8}}else{0_u8};
            let sum=cells.iter().zip(self.taps).fold(0_u64,|total,(cell,(_,weight))|total.saturating_add(u64::from(cell.rgb[channel]>>shift).saturating_mul(weight)));
            let packed=u8::try_from(sum.checked_div(self.denominator).unwrap_or(0_u64)).unwrap_or(0_u8);*value=if !native {packed}else if channel==1_usize&&format==PixelFormat::Rgb565 {expand6(packed)}else{expand5(packed)};
        }
        output
    }
}
/// A floored coordinate, fractional weights and checked clamped source-edge indices.
fn axis(numerator:i64,denominator:i64,length:i64)->Option<[(i64,u64);2]> {
    if denominator<=0_i64||length<=0_i64 {return None;}let lower=numerator.div_euclid(denominator);let fraction=numerator.rem_euclid(denominator);let maximum=length.checked_sub(1_i64)?;
    Some([(lower.clamp(0_i64,maximum),u64::try_from(denominator.checked_sub(fraction)?).ok()?),(lower.checked_add(1_i64)?.clamp(0_i64,maximum),u64::try_from(fraction).ok()?)])
}
/// Invert a clamped half-column on the original staggered temporary chart.
fn source(projection:Projection,column:i64,row:i64)->Option<MapPoint> {
    let x=column.checked_sub(row)?.div_euclid(2_i64).rem_euclid(i64::from(projection.width));
    Some(MapPoint::new(projection.minimum.x.checked_add(u16::try_from(x).ok()?)?,projection.minimum.y.checked_add(u16::try_from(row).ok()?)?))
}

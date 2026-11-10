//! Immutable route-leg lookup by canonical tile chunks; no viewport-wide million-leg scans.
use super::{MapPoint,Step};
use alloc::collections::{BTreeMap,BTreeSet};
use core::sync::atomic::{AtomicBool,Ordering};
use crate::gameplay::{GameplayError,runtime_error};

/// Pure performance partition in cells, never UI scale, route legality or map resampling.
const CHUNK:u16=16_u16;
/// Large-route locality and physical seam endpoint regression oracles.
#[cfg(test)]
mod tests;
/// Both endpoints index an adjacent leg, including genuine physical wrap seams.
#[derive(Debug,Clone,PartialEq,Eq)]
pub(super) struct Index {
    /// Indices retain original server order; endpoints never fabricate intermediates.
    chunks:BTreeMap<(u16,u16),Vec<usize>>,
}
impl Index {
    /// Build once on the read worker; same immutable forecast is shared across frames.
    pub(super) fn new(origin:MapPoint,steps:&[Step],cancel:&AtomicBool)->Result<Self,GameplayError> {
        let mut chunks:BTreeMap<_,Vec<_>>=BTreeMap::new();let mut previous=origin;
        for (index,step) in steps.iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {return Err(runtime_error("route preview index cancelled".to_owned()));}
            let first=(previous.x.div_euclid(CHUNK),previous.y.div_euclid(CHUNK));let second=(step.point.x.div_euclid(CHUNK),step.point.y.div_euclid(CHUNK));chunks.entry(first).or_default().push(index);if second!=first {chunks.entry(second).or_default().push(index);}previous=step.point;
        }Ok(Self {chunks})
    }
    /// Conservative signed camera tile bounds, sorted/deduplicated in original leg order.
    pub(super) fn within(&self,(low_x,high_x,low_y,high_y):(i32,i32,i32,i32))->Vec<usize> {
        if low_x>high_x||low_y>high_y||high_x<0_i32||high_y<0_i32||low_x>i32::from(u16::MAX)||low_y>i32::from(u16::MAX) {return Vec::new();}
        let chunk=|value:i32|u16::try_from(value.clamp(0_i32,i32::from(u16::MAX))).unwrap_or(0_u16).div_euclid(CHUNK);let first=(chunk(low_x),chunk(low_y));let last=(chunk(high_x),chunk(high_y));let mut indices=BTreeSet::new();
        for (&(_,row),legs) in self.chunks.range((first.0,first.1)..=(last.0,last.1)) {if row>=first.1&&row<=last.1 {indices.extend(legs.iter().copied());}}
        indices.into_iter().collect()
    }
}

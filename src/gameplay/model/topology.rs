//! Public coordinate topology shared by presentation and input, never terrain authority.
use super::{GameState, MapPoint};
use crate::gameplay::server::v2::World;
/// Fileless normalization, ties and invalid-world regressions.
#[cfg(test)]
mod tests;

/* Released ctp2_source/ctp2_code/gs/world/MapPoint.cpp::GetNeighborPosition and
 * gfx/tilesys/tiledmap.cpp::ScrollMap/CalculateWrap normalize only enabled axes.
 * Server internal/gameplay/engine/topology.go::{TileDelta,coordinate,adjacent}
 * is authoritative for its Cartesian grid, not retail's staggered coordinates.
 * These public bounds authorize coordinate math only, never hidden observations,
 * traversal permission or canonical movement. Missing legacy topology is bounded.
 */
/// Validated public fundamental domain with independent wrapping axes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Topology {
    /// Inclusive minimum canonical coordinate.
    minimum: MapPoint,
    /// Exclusive canonical storage limits.
    maximum: MapPoint,
    /// Whether each coordinate axis repeats.
    wrap: (bool, bool),
}
impl Topology {
    /// Validates explicit geometry without replacing invalid metadata with sight.
    pub(crate) fn from_world(world: &World) -> Option<Self> {
        let (width, height) = world.dimensions()?;
        Some(Self {
            minimum: MapPoint::new(
                u16::try_from(world.min_x).ok()?,
                u16::try_from(world.min_y).ok()?,
            ),
            maximum: MapPoint::new(width, height),
            wrap: (world.wrap_x, world.wrap_y),
        })
    }
    /// Local fixtures retain bounded declared dimensions; server bounds never shrink.
    pub(crate) fn from_state(state: &GameState) -> Option<Self> {
        if let Some(world) = state
            .viewer
            .as_ref()
            .and_then(|viewer| viewer.interface.world.as_ref())
        {
            return Self::from_world(world);
        }
        (state.width > 0_u16 && state.height > 0_u16).then_some(Self {
            minimum: MapPoint::new(0_u16, 0_u16),
            maximum: MapPoint::new(state.width, state.height),
            wrap: (false, false),
        })
    }
    /// Inclusive public minimum.
    pub(crate) const fn minimum(self) -> MapPoint {
        self.minimum
    }
    /// Exclusive public maximum.
    pub(crate) const fn maximum(self) -> MapPoint {
        self.maximum
    }
    /// Domain periods, not zero-origin storage dimensions.
    pub(crate) fn size(self) -> (i32, i32) {
        (
            i32::from(self.maximum.x).saturating_sub(i32::from(self.minimum.x)),
            i32::from(self.maximum.y).saturating_sub(i32::from(self.minimum.y)),
        )
    }
    /// Independent repeat flags.
    pub(crate) const fn wraps(self) -> (bool, bool) {
        self.wrap
    }
    /// Normalizes a signed display coordinate, rejecting bounded-axis overflow.
    pub(crate) fn normalize(self, x: i32, y: i32) -> Option<MapPoint> {
        Some(MapPoint::new(
            axis(x, self.minimum.x, self.maximum.x, self.wrap.0)?,
            axis(y, self.minimum.y, self.maximum.y, self.wrap.1)?,
        ))
    }
    /// Neighbor mapping uses only public topology, never neighboring terrain facts.
    pub(crate) fn offset(self, point: MapPoint, dx: i16, dy: i16) -> Option<MapPoint> {
        self.normalize(
            i32::from(point.x).checked_add(i32::from(dx))?,
            i32::from(point.y).checked_add(i32::from(dy))?,
        )
    }
    /// Shortest signed displacement; half-period ties preserve the direct sign.
    pub(crate) fn delta(self, from: MapPoint, to: MapPoint) -> (i32, i32) {
        let (width, height) = self.size();
        (
            delta(
                i32::from(to.x).saturating_sub(i32::from(from.x)),
                width,
                self.wrap.0,
            ),
            delta(
                i32::from(to.y).saturating_sub(i32::from(from.y)),
                height,
                self.wrap.1,
            ),
        )
    }
    /// Eight-neighbor distance used for input adjacency, not movement execution/cost.
    pub(crate) fn distance(self, from: MapPoint, to: MapPoint) -> u16 {
        let (dx, dy) = self.delta(from, to);
        u16::try_from(dx.unsigned_abs().max(dy.unsigned_abs())).unwrap_or(u16::MAX)
    }
}
/// Normalizes one axis using Euclidean remainder, including negative copies.
fn axis(value: i32, minimum: u16, maximum: u16, wrap: bool) -> Option<u16> {
    let low = i64::from(minimum);
    let high = i64::from(maximum);
    let normalized = if wrap {
        low.checked_add(
            i64::from(value)
                .checked_sub(low)?
                .rem_euclid(high.checked_sub(low)?),
        )?
    } else {
        i64::from(value)
    };
    (normalized >= low && normalized < high)
        .then(|| u16::try_from(normalized).ok())
        .flatten()
}
/// Selects the shorter wrapped displacement without changing even-period ties.
fn delta(value: i32, period: i32, wrap: bool) -> i32 {
    if !wrap {
        return value;
    }
    let positive = value.rem_euclid(period);
    let negative = positive.saturating_sub(period);
    match positive.abs().cmp(&negative.abs()) {
        core::cmp::Ordering::Less => positive,
        core::cmp::Ordering::Greater => negative,
        core::cmp::Ordering::Equal => value,
    }
}

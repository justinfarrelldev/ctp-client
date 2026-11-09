//! Owned exact visual dependencies, never a cloned canonical gameplay snapshot.
use crate::gameplay::{
    model::{GameState, MapFilters, MapPoint, MapTile},
    server::{
        ServerProjection, ServerTileProjection, observations,
        roster::PlayerRoster,
        v2::{Contract, World},
    },
};
use alloc::{
    collections::{BTreeMap, BTreeSet},
    string::String,
    vec::Vec,
};
use serde_json::Value;

/* Released ctp2_source/ctp2_code/gfx/tilesys/tiledmap.cpp::RepaintTiles/ScrollMap
 * retain ground independently of UnitActor/city captions and UI state. Preserve
 * exactly the existing client ground-damage decisions, including same-revision
 * data, LAST-coordinate observations, river/overlay/influence/domain/palette.
 * A live reveal spent4.481ms refreshing a full cloned GameState with unrelated
 * rules/actions/research/unit/city reports. Own only these visual inputs, not a
 * partial/fabricated canonical world or a revision/pointer-based shortcut. No
 * gameplay authority, LDL/control geometry, scaling, art or painter changes.
 */
/// Complete retained ground inputs, independent of commands/actor/UI payloads.
#[derive(Debug)]
pub(super) struct Inputs {
    /// Hidden-map policy remains distinct from a local preview.
    authoritative: bool,
    /// Exact canonical grid extents used for cell-index dependencies.
    dimensions: (u16, u16),
    /// Existing conservative complete model-tile equality, including fog/art.
    tiles: crate::gameplay::shared_vec::SharedVec<MapTile>,
    /// All existing display switches preserve their prior invalidation semantics.
    filters: MapFilters,
    /// Exact public palette slots/availability, never guessed from owner IDs.
    roster: PlayerRoster,
    /// Explicit observed ground only; no private game/session substitute.
    viewer: Option<Viewer>,
}
/// Only projected inputs consumed by terrain/observations and border policies.
#[derive(Debug)]
struct Viewer {
    /// Public wrap/extents and coordinate semantics.
    world: Option<World>,
    /// Explicit source observation/river capability semantics.
    contract: Option<Contract>,
    /// Keep exact prior improvement-definition equality, including absent/null.
    improvements: Option<Value>,
    /// Original order retained; duplicate coordinates use LAST row for damage.
    tiles: Vec<Tile>,
    /// Source city identity/current visibility, not captions/queues/accounts.
    cities: Vec<City>,
    /// Visible observed-city membership can affect distant influence borders.
    influence: BTreeSet<String>,
}
/// Exact observed image/border/overlay identity, with no arbitrary facts bag.
#[derive(Debug)]
struct Tile {
    /// Exact source ID rather than a coordinate-only alias.
    id: String,
    /// Canonical coordinate; order changes and relocations remain observable.
    point: MapPoint,
    /// Received terrain identity, independent of installed art fallbacks.
    terrain: String,
    /// Raw exposed river availability preserves prior conservative equality.
    river: Option<bool>,
    /// Exact effective observed source geometry, not inferred hidden connectivity.
    geometry: Option<(u8, bool)>,
    /// Known neutral/owned/unknown remain distinct through Option.
    owner: Option<String>,
    /// Current observed influence assignment, never a local radius simulation.
    influence: Option<String>,
    /// Last-seen/current status affects shading and source border membership.
    stale: bool,
    /// Only order-sensitive improvement/remaining pairs read by ground painting.
    overlays: Vec<(String, u32)>,
}
/// Minimal city fields used by existing terrain-domain/influence invalidation.
#[derive(Debug)]
struct City {
    /// Exact source identity.
    id: String,
    /// Source observed tile binding, not a guessed model position.
    tile_id: String,
    /// Current/remembered membership status.
    stale: bool,
}
impl Inputs {
    /// Own only actual visual dependencies; never clone unrelated DTO payloads.
    pub(super) fn capture(state: &GameState) -> Self {
        Self {
            authoritative: state.authoritative,
            dimensions: (state.width, state.height),
            tiles: state.tiles.clone(),
            filters: state.filters,
            roster: state.roster.clone(),
            viewer: state.viewer.as_ref().map(Viewer::capture),
        }
    }
    /// Warm checks allocate no snapshots and remain independent of revisions.
    pub(super) fn matches(&self, state: &GameState) -> bool {
        self.base_matches(state)
            && self.tiles == state.tiles
            && match (self.viewer.as_ref(), state.viewer.as_ref()) {
                (None, None) => true,
                (Some(old), Some(new)) => old.matches(new),
                (Some(_), None) | (None, Some(_)) => false,
            }
    }
    /// Retain exact local canonical damage; None means a changed global domain.
    pub(super) fn changed(&self, state: &GameState) -> Option<BTreeSet<MapPoint>> {
        if !self.base_matches(state) || state.width == 0_u16 {
            return None;
        }
        let mut points = BTreeSet::new();
        let width = usize::from(state.width);
        for (index, (old, new)) in self.tiles.iter().zip(&state.tiles).enumerate() {
            if old != new {
                points.insert(MapPoint::new(
                    u16::try_from(index.rem_euclid(width)).ok()?,
                    u16::try_from(index.div_euclid(width)).ok()?,
                ));
            }
        }
        match (self.viewer.as_ref(), state.viewer.as_ref()) {
            (None, None) => {}
            (Some(old), Some(new)) => {
                if !old.same_domain(new) {
                    return None;
                }
                let previous: BTreeMap<_, _> =
                    old.tiles.iter().map(|tile| (tile.point, tile)).collect();
                let current: BTreeMap<_, _> = new
                    .tiles
                    .iter()
                    .map(|tile| (MapPoint::new(tile.x, tile.y), tile))
                    .collect();
                for point in previous.keys().chain(current.keys()) {
                    let equal = match (previous.get(point), current.get(point)) {
                        (Some(a), Some(b)) => a.matches(new, b),
                        (None, None) => true,
                        (Some(_), None) | (None, Some(_)) => false,
                    };
                    if !equal {
                        points.insert(*point);
                    }
                }
            }
            (Some(_), None) | (None, Some(_)) => return None,
        }
        Some(points)
    }
    /// Existing global policy/shape/palette changes cannot be treated as local.
    fn base_matches(&self, state: &GameState) -> bool {
        self.authoritative == state.authoritative
            && self.dimensions == (state.width, state.height)
            && self.tiles.len() == state.tiles.len()
            && self.filters == state.filters
            && self.roster == state.roster
    }
}
impl Viewer {
    /// Canonical ordered input ownership, with pre-resolved public river data.
    fn capture(viewer: &ServerProjection) -> Self {
        Self {
            world: viewer.interface.world.clone(),
            contract: viewer.interface.contract.clone(),
            improvements: viewer
                .interface
                .rules
                .as_ref()
                .map(|rules| rules["terrain_improvements"].clone()),
            tiles: viewer
                .tiles
                .iter()
                .map(|tile| Tile::capture(viewer, tile))
                .collect(),
            cities: viewer
                .cities
                .iter()
                .map(|city| City {
                    id: city.id.clone(),
                    tile_id: city.tile_id.clone(),
                    stale: city.stale,
                })
                .collect(),
            influence: influence(viewer).into_iter().map(String::from).collect(),
        }
    }
    /// Ordered rows and all existing ground dependencies are still compared.
    fn matches(&self, viewer: &ServerProjection) -> bool {
        self.domain_values_match(viewer)
            && self.tiles.len() == viewer.tiles.len()
            && self
                .tiles
                .iter()
                .zip(&viewer.tiles)
                .all(|(old, new)| old.matches(viewer, new))
    }
    /// Preserve global source/visibility semantics rather than snapshot hints.
    fn same_domain(&self, viewer: &ServerProjection) -> bool {
        self.domain_values_match(viewer)
            && self
                .influence
                .iter()
                .map(String::as_str)
                .eq(influence(viewer))
    }
    /// Equal ordered tile IDs/staleness plus these city values already prove
    /// unchanged influence membership, without building a warm-frame index.
    fn domain_values_match(&self, viewer: &ServerProjection) -> bool {
        self.world == viewer.interface.world
            && self.contract == viewer.interface.contract
            && self.improvements.as_ref()
                == viewer
                    .interface
                    .rules
                    .as_ref()
                    .map(|rules| &rules["terrain_improvements"])
            && self.cities.len() == viewer.cities.len()
            && self.cities.iter().zip(&viewer.cities).all(|(old, new)| {
                old.id == new.id && old.tile_id == new.tile_id && old.stale == new.stale
            })
    }
}
impl Tile {
    /// Copy only input values that original ground/overlay decisions consume.
    fn capture(viewer: &ServerProjection, tile: &ServerTileProjection) -> Self {
        Self {
            id: tile.id.clone(),
            point: MapPoint::new(tile.x, tile.y),
            terrain: tile.terrain.clone(),
            river: tile.river,
            geometry: geometry(viewer, tile),
            owner: tile.owner_id.clone(),
            influence: tile.influence_city_id.clone(),
            stale: tile.stale,
            overlays: overlays(tile)
                .map(|(id, remaining)| (id.to_owned(), remaining))
                .collect(),
        }
    }
    /// Actual supplied values, not arbitrary facts or a mutation-prone pointer.
    fn matches(&self, viewer: &ServerProjection, tile: &ServerTileProjection) -> bool {
        self.id == tile.id
            && self.point == MapPoint::new(tile.x, tile.y)
            && self.terrain == tile.terrain
            && self.river == tile.river
            && self.geometry == geometry(viewer, tile)
            && self.owner == tile.owner_id
            && self.influence == tile.influence_city_id
            && self.stale == tile.stale
            && self
                .overlays
                .iter()
                .map(|entry| (entry.0.as_str(), entry.1))
                .eq(overlays(tile))
    }
}
/// Pure visual-key/cache-hit/ownership regressions, no I/O or services.
#[cfg(test)]
mod tests;

/// Same public observed river interpretation used by the existing renderer.
fn geometry(viewer: &ServerProjection, tile: &ServerTileProjection) -> Option<(u8, bool)> {
    observations::river(viewer, tile).map(|river| (river.edges, river.beach))
}
/// Ordered overlay input values; malformed remaining values preserve old zero.
fn overlays(tile: &ServerTileProjection) -> impl Iterator<Item = (&str, u32)> {
    tile.facts["overlays"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            Some((
                entry["improvement_id"].as_str()?,
                entry["remaining"]
                    .as_u64()
                    .and_then(|value| u32::try_from(value).ok())
                    .unwrap_or(0_u32),
            ))
        })
}
/// Match `ObservedTiles::update` current city membership exactly, including the
/// independent observed ID set (not just LAST-coordinate terrain precedence).
fn influence(viewer: &ServerProjection) -> BTreeSet<&str> {
    let visible: BTreeSet<_> = viewer
        .tiles
        .iter()
        .filter(|tile| !tile.stale && !tile.id.is_empty())
        .map(|tile| tile.id.as_str())
        .collect();
    viewer
        .cities
        .iter()
        .filter(|city| {
            !city.stale
                && !city.id.is_empty()
                && !city.tile_id.is_empty()
                && visible.contains(city.tile_id.as_str())
        })
        .map(|city| city.id.as_str())
        .collect()
}

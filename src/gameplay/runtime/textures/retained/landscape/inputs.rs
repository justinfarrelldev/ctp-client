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

#[cfg(test)]
std::thread_local! {
    /// Per-test actual observed row validation, with no timing/native hooks or shared globals.
    static ROW_CHECKS:core::cell::Cell<usize>=const {core::cell::Cell::new(0_usize)};
}
/// Inspect/reset actual current-test row validation work.
#[cfg(test)]
pub(super) fn row_checks(reset:bool)->usize {ROW_CHECKS.with(|count|if reset {count.replace(0_usize)}else{count.get()})}

/* Released ctp2_source/ctp2_code/gfx/tilesys/tiledmap.cpp::RepaintTiles/ScrollMap
 * retain ground independently of UnitActor/city captions and UI state. Preserve
 * actual ground dependencies, including same-revision data, LAST-coordinate
 * observations, river/overlay/influence/domain/palette (layer exclusions below).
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
    /// Immutable model-tile owner; compare ground fields, not separately painted goods.
    tiles: crate::gameplay::shared_vec::SharedVec<MapTile>,
    /// Only source ground switches; captions/radar/goods remain separately painted layers.
    filters:GroundFlags,
    /// Exact public palette slots/availability, never guessed from owner IDs.
    roster: PlayerRoster,
    /// Explicit observed ground only; no private game/session substitute.
    viewer: Option<Viewer>,
}
/* Released ctp2_source/ctp2_code/gfx/tilesys/tiledmap.cpp::TiledMap::{RepaintTiles,
 * ScrollMap}, gfx/tilesys/tiledraw.cpp::TiledMap::DrawCityNames and gfx/spritesys/
 * goodactor.cpp::GoodActor::Draw separate ground/captions/resource actors;
 * ui/aui_ctp2/radarmap.cpp::RadarMap::DrawThis owns installed english/uidata/
 * layouts/controlpanel.ldl::RadarWindow.RadarMap. The current unchanged ground
 * painter reads only fog/grid/political/city-influence flags; resource SPRs use
 * GoodActor separately. Keep all source controls/profile/input semantics, but
 * their unrelated caption/radar/trade flags or good IDs cannot purge terrain.
 * This does not add missing authoritative trade-route drawing or new scaling.
 */
/// Exact independently drawable source ground switches, not the whole preferences model.
#[derive(Debug,PartialEq,Eq)]
struct GroundFlags {
    /// Existing unknown/explored shading policy.
    fog:bool,
    /// Existing native ground diamond grid.
    grid:bool,
    /// Independent source national territory/city influence boundary switches.
    borders:(bool,bool),
}
impl From<MapFilters> for GroundFlags {
    fn from(value:MapFilters)->Self {Self {fog:value.fog_of_war,grid:value.grid,borders:(value.political_borders,value.city_influence)}}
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
    /// Non-owning proof of the exact current observed array, never hidden DTO retention.
    tile_owner:crate::gameplay::shared_vec::Stamp<ServerTileProjection>,
    /// `observations::river` admits geometry only through the current envelope revision.
    geometry_revision:i64,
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
            filters:GroundFlags::from(state.filters),
            roster: state.roster.clone(),
            viewer: state.viewer.as_ref().map(Viewer::capture),
        }
    }
    /// Warm checks allocate no snapshots and never substitute revision-only equality.
    pub(super) fn matches(&self, state: &GameState) -> bool {
        self.base_matches(state)
            && (self.tiles==state.tiles||self.tiles.iter().zip(&state.tiles).all(|(old,new)|ground_tile(old,new)))
            && match (self.viewer.as_ref(), state.viewer.as_ref()) {
                (None, None) => true,
                (Some(old), Some(new)) => old.matches(new),
                (Some(_), None) | (None, Some(_)) => false,
            }
    }
    /// Adopt actual current immutable owners ONLY after their exact drawable values match.
    pub(super) fn validate(&mut self,state:&GameState)->bool {
        let matches=self.matches(state);
        if matches {
            self.tiles.clone_from(&state.tiles);
            if let (Some(previous),Some(current))=(self.viewer.as_mut(),state.viewer.as_ref()) {previous.tile_owner=current.tiles.stamp();previous.geometry_revision=current.revision;}
        }
        matches
    }
    /// Retain exact local canonical damage; None means a changed global domain.
    pub(super) fn changed(&self, state: &GameState) -> Option<BTreeSet<MapPoint>> {
        if !self.base_matches(state) || state.width == 0_u16 {
            return None;
        }
        let mut points = BTreeSet::new();
        let width = usize::from(state.width);
        for (index, (old, new)) in self.tiles.iter().zip(&state.tiles).enumerate() {
            if !ground_tile(old,new) {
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
            && self.filters==GroundFlags::from(state.filters)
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
            tile_owner:viewer.tiles.stamp(),geometry_revision:viewer.revision,
            influence: influence(viewer).into_iter().map(String::from).collect(),
        }
    }
    /// Ordered rows and all existing ground dependencies are still compared.
    fn matches(&self, viewer: &ServerProjection) -> bool {
        /* server/observations.rs::river gates supplied geometry on contract
         * support AND observed_revision<=viewer.revision. A shared plain owned
         * tile array alone therefore cannot prove equal ground. Preserve the
         * exact domain/rules/city inputs AND geometry revision context before
         * using its non-owning non-ABA COW witness; otherwise validate actual
         * ordered row values/geometry as before. This never infers hidden river
         * connectivity from canonical neighbors or authorizes gameplay by ID.
         */
        self.domain_values_match(viewer)
            && self.tiles.len() == viewer.tiles.len()
            && ((self.geometry_revision==viewer.revision&&self.tile_owner.matches(&viewer.tiles))||self.tiles.iter().zip(&viewer.tiles).all(|(old,new)|old.matches(viewer,new)))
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
        #[cfg(test)]
        ROW_CHECKS.with(|count|count.set(count.get().saturating_add(1_usize)));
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

/// Actual ground model fields; good IDs belong exclusively to the separate resource actor.
fn ground_tile(old:&MapTile,new:&MapTile)->bool {
    old.terrain==new.terrain&&old.art_base_type==new.art_base_type&&old.river==new.river&&old.feature==new.feature&&old.fog==new.fog
}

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
